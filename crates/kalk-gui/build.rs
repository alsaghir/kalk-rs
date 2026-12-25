// SPDX-License-Identifier: GPL-3.0-or-later

//! Generates the C++ side of the bridge and bundles the QML files.

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(
        QmlModule::new("io.github.alsaghir.kalkrs").qml_file("qml/Main.qml"),
    )
    .file("src/calculator.rs")
    .build();
}
