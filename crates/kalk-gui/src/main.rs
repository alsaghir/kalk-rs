// SPDX-License-Identifier: GPL-3.0-or-later

//! The kalk-rs window. Calculator behaviour lives in `kalk-input`.

#[expect(
    unsafe_code,
    clippy::unnecessary_box_returns,
    reason = "cxx-qt generates both, and rejects this attribute on the bridge itself"
)]
mod calculator;

use std::{env, process};

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQuickStyle, QString, QUrl};

const MAIN_QML: &str = "qrc:/qt/qml/io/github/alsaghir/kalkrs/qml/Main.qml";

fn main() {
    let mut app = QGuiApplication::new();
    if env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
        QQuickStyle::set_style(&QString::from("org.kde.desktop"));
    }

    let mut engine = QQmlApplicationEngine::new();
    let mut engine = engine.pin_mut();
    engine
        .as_mut()
        // Qt has already printed the reason; without a window the app would hang.
        .on_object_creation_failed(|_, _| process::exit(1))
        .release();
    engine.load(&QUrl::from(MAIN_QML));

    process::exit(app.pin_mut().exec());
}
