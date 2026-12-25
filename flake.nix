{
  description = "kalk-rs: a calculator built with Rust and Kirigami";

  # ============================================================================
  # Flake inputs (exact revisions are pinned in flake.lock)
  # ============================================================================
  inputs = {
    # Package set providing Qt, Kirigami, system libraries, CLI tools
    # (cargo-nextest, cargo-deny, nixfmt, codelldb), and formatters.
    # Shallow git, not a tarball: some networks truncate large GitHub tarballs.
    nixpkgs.url = "git+https://github.com/NixOS/nixpkgs?ref=nixos-unstable&shallow=1";

    # Crane splits dependency compilation (`buildDepsOnly`) from workspace
    # builds/checks, so editing workspace `.rs` files reuses cached third-party
    # crates from the Nix store.
    crane.url = "github:ipetkov/crane";

    # Reads the exact Rust toolchain declared in `rust-toolchain.toml` without
    # re-importing nixpkgs with an overlay (`nixpkgs.legacyPackages` is used
    # directly). `follows` avoids evaluating a second copy of nixpkgs.
    fenix = {
      url = "github:nix-community/fenix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      nixpkgs,
      crane,
      fenix,
      ...
    }:
    let
      inherit (nixpkgs) lib;

      cargoToml = lib.importTOML ./Cargo.toml;
      manifest = cargoToml.workspace.package or cargoToml.package;
      toolchainFile = ./rust-toolchain.toml;
      toolchainChannel = (lib.importTOML toolchainFile).toolchain.channel;

      project = {
        # Derived from Cargo.toml so version, licence, MSRV and URLs never drift.
        name = "kalk-rs";
        description = manifest.description or "Calculator built with Rust and Kirigami";
        inherit (manifest) version repository license;
        rustVersion = manifest.rust-version;

        # Target architectures exposed by checks, packages, devShells and formatter.
        systems = [
          "x86_64-linux"
        ];

        # Paths to manifests and policy files outside Cargo's default source set.
        inherit toolchainFile;
        # Hash of the rustup manifest for `rust-toolchain.toml` (update on Rust bumps).
        toolchainSha256 = "sha256-t1CsQqHaN+T3yycrJ5JtzP14MqXFAuxXBqS7nG4fRB8=";
        # Set to `null` in projects without `deny.toml`.
        denyFile = ./deny.toml;

        # Non-Rust files read by build scripts (`build.rs`) that crane's
        # `commonCargoSources` filter would otherwise strip out of the sandbox.
        extraSourceExtensions = [ "qml" ];
        extraSourceNames = [ ];

        # Workspace crates installed by `packages.default`. Leave empty for
        # library-only workspaces (omits `packages` output).
        releasePackages = [ ];

        # Build-host tools (e.g. pkgs.pkg-config) and compile-time linked C libraries.
        nativeBuildInputs = _pkgs: [ ];
        buildInputs = pkgs: [
          pkgs.libGL # Qt Quick links against libGLX/libOpenGL
        ];

        # Qt modules to compile and link against, merged into one prefix because
        # cxx-qt locates every module through a single `qmake`. No-op when empty.
        qtModules = pkgs: [
          pkgs.qt6.qtdeclarative
          pkgs.qt6.qtsvg
        ];

        # QML modules, Qt plugins and icon themes loaded at runtime (their
        # propagated dependencies are found automatically). No-op when empty.
        qmlPackages = pkgs: [
          pkgs.kdePackages.kirigami
          pkgs.kdePackages.qqc2-desktop-style
          pkgs.kdePackages.breeze-icons
        ];

        # Shared libraries loaded dynamically at runtime via `dlopen`. Injected
        # via `patchelf --add-rpath` on packaged binaries and `LD_LIBRARY_PATH`
        # in the devShell (no-op when empty).
        runtimeLibs = _pkgs: [ ];

        # Extra interactive tools added only to the devShell (beyond check tools).
        extraDevPackages = _pkgs: [ ];

        # External assets fetched by Nix and symlinked into the working tree on
        # `nix develop` / `direnv` entry (`"<relative-dest>" = <derivation>;`).
        devSymlinks = _pkgs: { };

        # GSettings schema packages exposed via `XDG_DATA_DIRS` in the devShell
        # (needed by GTK3/WebKitGTK apps on Wayland; no-op when empty).
        gsettingsSchemas = _pkgs: [ ];

        # Optional per-project shell lines appended to `shellHook`.
        extraShellHook = "";
      };

      # ========================================================================
      # Generic Rust + Crane builder
      # ========================================================================
      perSystem =
        system:
        let
          # Reuse nixpkgs directly without applying an overlay (faster evaluation).
          pkgs = nixpkgs.legacyPackages.${system};

          # Bind crane to the exact Rust toolchain in `rust-toolchain.toml` via fenix.
          # Passing a function lets crane splice the toolchain when cross-compiling.
          mkRustToolchain =
            p:
            fenix.packages.${p.stdenv.hostPlatform.system}.fromToolchainFile {
              file = project.toolchainFile;
              sha256 = project.toolchainSha256;
            };
          rustToolchain = mkRustToolchain pkgs;
          craneLib = (crane.mkLib pkgs).overrideToolchain mkRustToolchain;

          # --------------------------------------------------------------------
          # Filtered source sets (`lib.fileset`)
          #
          # Filtering out docs, README, flake.nix, etc. prevents unrelated edits
          # from invalidating Rust builds and checks.
          # --------------------------------------------------------------------
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions (
              [ (craneLib.fileset.commonCargoSources ./.) ]
              ++ lib.optional (project.extraSourceExtensions != [ ] || project.extraSourceNames != [ ]) (
                lib.fileset.fileFilter (
                  file:
                  (lib.any file.hasExt project.extraSourceExtensions) || (lib.elem file.name project.extraSourceNames)
                ) ./.
              )
            );
          };

          nixSrc = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.fileFilter (file: file.hasExt "nix") ./.;
          };

          denySrc = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [
              (craneLib.fileset.commonCargoSources ./.)
              project.denyFile
            ];
          };

          runtimeLibs = project.runtimeLibs pkgs;
          packageFlags = lib.concatMapStringsSep " " (p: "--package ${p}") project.releasePackages;

          # --------------------------------------------------------------------
          # Qt: one merged prefix for building, search paths for running
          # --------------------------------------------------------------------
          qtModules = project.qtModules pkgs;
          qtEnv = lib.optional (qtModules != [ ]) (pkgs.qt6.env "${project.name}-qt" qtModules);
          # Propagated dependencies refer to `dev` outputs; plugins and QML are in `out`.
          qtRuntime = lib.unique (
            map (p: p.out or p) (lib.closePropagation (qtModules ++ project.qmlPackages pkgs))
          );

          # --------------------------------------------------------------------
          # Shared Cargo args & cached dependency layer
          #
          # `buildDepsOnly` stubs out workspace `.rs` files and compiles every
          # Cargo.lock dependency once into `/nix/store`. Rebuilt only when
          # Cargo.toml or Cargo.lock changes.
          # --------------------------------------------------------------------
          commonArgs = {
            inherit src;
            inherit (project) version;
            pname = project.name;
            strictDeps = true;
            nativeBuildInputs = project.nativeBuildInputs pkgs ++ qtEnv;
            buildInputs = project.buildInputs pkgs ++ qtEnv;
          };

          cargoArtifacts = craneLib.buildDepsOnly commonArgs;

          # --------------------------------------------------------------------
          # Optional release package (`nix build` / `nix run`)
          # --------------------------------------------------------------------
          packages = lib.optionalAttrs (project.releasePackages != [ ]) {
            default = craneLib.buildPackage (
              commonArgs
              // {
                inherit cargoArtifacts;
                cargoExtraArgs = "--locked ${packageFlags}";
                # Unit/integration tests run in the dedicated `checks.nextest` derivation.
                doCheck = false;
                # Patch ELF rpath instead of wrapping with LD_LIBRARY_PATH so library
                # paths never leak into child processes.
                postFixup = lib.optionalString (runtimeLibs != [ ]) ''
                  for bin in "$out"/bin/*; do
                    patchelf --add-rpath ${lib.makeLibraryPath runtimeLibs} "$bin"
                  done
                '';
                meta = {
                  inherit (project) description;
                  homepage = project.repository;
                  license = lib.getLicenseFromSpdxId project.license;
                  platforms = project.systems;
                };
              }
            );
          };

          # --------------------------------------------------------------------
          # Checks (`nix flake check -L` runs all of these)
          # Run a single check with:
          #   nix build --no-link .#checks.<system>.<name> -L
          # --------------------------------------------------------------------
          checks = {
            # Rust formatting (`cargo fmt --all -- --check`).
            fmt = craneLib.cargoFmt {
              inherit (commonArgs) src pname version;
            };

            # Clippy across all targets with warnings denied.
            clippy = craneLib.cargoClippy (
              commonArgs
              // {
                inherit cargoArtifacts;
                cargoClippyExtraArgs = "--all-targets -- --deny warnings";
              }
            );

            # Workspace tests via cargo-nextest (one isolated process per test).
            nextest = craneLib.cargoNextest (
              commonArgs
              // {
                inherit cargoArtifacts;
                # The Nix build sandbox has no /etc/ssl/certs; provide nixpkgs' CA bundle
                # so tests creating TLS clients work without special-casing.
                SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
              }
            );

            # Verify RFC 166 Nix formatting (`nix fmt`).
            nixfmt = pkgs.runCommand "${project.name}-nixfmt" { nativeBuildInputs = [ pkgs.nixfmt ]; } ''
              find ${nixSrc} -name '*.nix' -exec nixfmt --check {} +
              touch $out
            '';

            # Keep Cargo.toml `rust-version` aligned with `rust-toolchain.toml`
            # (accepts either major.minor like "1.100" or full "1.100.1").
            rust-version = pkgs.runCommand "${project.name}-rust-version" { } (
              if
                toolchainChannel == project.rustVersion
                || lib.versions.majorMinor toolchainChannel == project.rustVersion
              then
                "touch $out"
              else
                ''
                  echo "Cargo.toml rust-version (${project.rustVersion}) != rust-toolchain.toml channel (${toolchainChannel})" >&2
                  exit 1
                ''
            );
          }
          // lib.optionalAttrs (project.denyFile != null) {
            # Licence, dependency-ban, and source-origin checks (offline; advisories
            # require network access: run `cargo deny check advisories`).
            deny = craneLib.cargoDeny {
              inherit (commonArgs) pname version;
              src = denySrc;
            };
          };
        in
        {
          inherit checks packages;

          # --------------------------------------------------------------------
          # Interactive dev shell (`nix develop` / direnv `.envrc`)
          #
          # `inherit checks;` pulls in the pinned Rust toolchain and every check
          # tool (cargo-nextest, cargo-deny, nixfmt) automatically.
          # --------------------------------------------------------------------
          devShells.default =
            let
              # Mason's prebuilt codelldb fails on NixOS; expose nixpkgs' adapter for LazyVim.
              codelldb = pkgs.vscode-extensions.vadimcn.vscode-lldb;
              codelldbBin = pkgs.runCommand "codelldb-bin" { } ''
                mkdir -p "$out/bin"
                ln -s "${codelldb}/share/vscode/extensions/vadimcn.vscode-lldb/adapter/codelldb" "$out/bin/codelldb"
              '';

              shellName = "${project.name}-devshell";

              # IDEs run `.sdk/bin/cargo` without the shell's compiler and library
              # paths, so load them through direnv when they are missing.
              cargoInShell = pkgs.writeShellScriptBin "cargo" ''
                if [ "''${DEV_SHELL:-}" != ${lib.escapeShellArg shellName} ]; then
                  # nix-direnv needs `nix`, which an IDE's PATH may lack.
                  export PATH="$PATH:/nix/var/nix/profiles/default/bin:/run/current-system/sw/bin"
                  exec ${lib.getExe pkgs.direnv} exec "$PWD" ${rustToolchain}/bin/cargo "$@"
                fi
                exec ${rustToolchain}/bin/cargo "$@"
              '';

              # Aggregate all dev/toolchain binaries into one store path so `.sdk/bin`
              # is atomically updated on shell entry with no stale symlinks.
              sdkBin = pkgs.buildEnv {
                name = "${project.name}-sdk-bin";
                paths = [
                  (lib.hiPrio cargoInShell)
                  rustToolchain
                  pkgs.cargo-nextest
                  pkgs.nixfmt
                  codelldbBin
                ]
                ++ lib.optional (project.denyFile != null) pkgs.cargo-deny
                ++ commonArgs.nativeBuildInputs
                ++ project.extraDevPackages pkgs;
                pathsToLink = [ "/bin" ];
              };

              # Expose the pinned Rust sysroot (bin + rust-src) and unified tool bin
              # under `.sdk/` for IDEs (RustRover, LazyVim, etc.), merged with any
              # project-specific symlinks.
              devSymlinks = {
                ".sdk/rust" = rustToolchain;
                ".sdk/bin" = "${sdkBin}/bin";
              }
              // project.devSymlinks pkgs;

              devSymlinksHook = lib.concatStringsSep "\n" (
                lib.mapAttrsToList (dest: target: ''
                  mkdir -p "$(dirname ${lib.escapeShellArg dest})"
                  if [ -d ${lib.escapeShellArg dest} ] && [ ! -L ${lib.escapeShellArg dest} ]; then
                    rm -rf ${lib.escapeShellArg dest}
                  fi
                  ln -sfn ${lib.escapeShellArg "${target}"} ${lib.escapeShellArg dest}
                '') devSymlinks
              );

              xdgDataDirs = lib.concatStringsSep ":" (
                map pkgs.glib.getSchemaDataDirPath (project.gsettingsSchemas pkgs)
                ++ map (p: "${p}/share") (project.qmlPackages pkgs)
              );
              xdgDataDirsHook = lib.optionalString (xdgDataDirs != "") ''
                export XDG_DATA_DIRS="${xdgDataDirs}''${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
              '';

              qtHook = lib.optionalString (qtRuntime != [ ]) ''
                export NIXPKGS_QT6_QML_IMPORT_PATH="${lib.makeSearchPath pkgs.qt6.qtbase.qtQmlPrefix qtRuntime}"
                export QT_PLUGIN_PATH="${lib.makeSearchPath pkgs.qt6.qtbase.qtPluginPrefix qtRuntime}"
                # NixOS provides GPU drivers in /run/opengl-driver; elsewhere use nixpkgs' Mesa.
                if [ ! -e /run/opengl-driver ]; then
                  export __EGL_VENDOR_LIBRARY_DIRS="${pkgs.mesa}/share/glvnd/egl_vendor.d"
                  export LIBGL_DRIVERS_PATH="${pkgs.mesa}/lib/dri"
                fi
              '';

              ldLibraryPathHook = lib.optionalString (runtimeLibs != [ ]) ''
                export LD_LIBRARY_PATH="${lib.makeLibraryPath runtimeLibs}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
              '';
            in
            craneLib.devShell {
              inherit checks;
              name = shellName;
              DEV_SHELL = shellName; # tells `cargoInShell` that the environment is loaded
              # Fortify needs optimisation; without this every debug C++ file warns.
              hardeningDisable = [ "fortify" ];
              packages = [ codelldbBin ] ++ project.extraDevPackages pkgs;
              shellHook = ''
                ${devSymlinksHook}
                # Cargo looks for subcommands in its own bin directory first unless PATH
                # lists it; listing it last stops rustup's cargo-fmt/clippy taking over.
                export PATH="$PWD/.sdk/bin:$PWD/target/debug:$PATH:''${CARGO_HOME:-$HOME/.cargo}/bin"
                ${xdgDataDirsHook}
                ${qtHook}
                ${ldLibraryPathHook}
                ${project.extraShellHook}
                echo "${project.name} dev shell: $(rustc --version)"
              '';
            };

          formatter = pkgs.nixfmt-tree;
        };

      bySystem = lib.genAttrs project.systems perSystem;
    in
    {
      checks = lib.mapAttrs (_: outputs: outputs.checks) bySystem;
      devShells = lib.mapAttrs (_: outputs: outputs.devShells) bySystem;
      formatter = lib.mapAttrs (_: outputs: outputs.formatter) bySystem;
    }
    // lib.optionalAttrs (project.releasePackages != [ ]) {
      packages = lib.mapAttrs (_: outputs: outputs.packages) bySystem;
    };
}
