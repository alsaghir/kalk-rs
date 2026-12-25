// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes [`Input`] available to QML as `Calculator`.

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use kalk_input::Input;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, text, READ = text, NOTIFY = changed)]
        #[qproperty(QString, preview, READ = preview, NOTIFY = changed)]
        #[qproperty(QString, error, READ = error, NOTIFY = changed)]
        type Calculator = super::State;

        fn text(self: &Calculator) -> QString;
        fn preview(self: &Calculator) -> QString;
        fn error(self: &Calculator) -> QString;

        #[qsignal]
        fn changed(self: Pin<&mut Calculator>);

        #[qinvokable]
        fn insert(self: Pin<&mut Calculator>, text: &QString);
        #[qinvokable]
        fn backspace(self: Pin<&mut Calculator>);
        #[qinvokable]
        fn clear(self: Pin<&mut Calculator>);
        #[qinvokable]
        fn equals(self: Pin<&mut Calculator>);
    }
}

/// The Rust half of `Calculator`.
#[derive(Debug, Default)]
pub struct State {
    input: Input,
}

impl ffi::Calculator {
    fn text(&self) -> QString {
        QString::from(self.input.text())
    }

    /// Empty while there is no result to show.
    fn preview(&self) -> QString {
        self.input
            .preview()
            .map_or_default(|value| QString::from(value.to_string()))
    }

    /// Empty while there is no error.
    fn error(&self) -> QString {
        self.input
            .error()
            .map_or_default(|error| QString::from(error.to_string()))
    }

    fn insert(self: Pin<&mut Self>, text: &QString) {
        self.edit(|input| input.insert(&String::from(text)));
    }

    fn backspace(self: Pin<&mut Self>) {
        self.edit(Input::backspace);
    }

    fn clear(self: Pin<&mut Self>) {
        self.edit(Input::clear);
    }

    fn equals(self: Pin<&mut Self>) {
        self.edit(Input::equals);
    }

    fn edit(mut self: Pin<&mut Self>, change: impl FnOnce(&mut Input)) {
        change(&mut self.as_mut().rust_mut().input);
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    use cxx_qt_lib::{QByteArray, QCoreApplication, QQmlApplicationEngine, QUrl};

    /// Exits with 0 when QML sees every change, or the number of the failed step.
    const SCRIPT: &str = r#"
        import QtQml
        import io.github.alsaghir.kalkrs

        QtObject {
            property Calculator calculator: Calculator {}
            // Bindings, so that a missing change signal fails the test.
            property string shown: calculator.text + "|" + calculator.preview + "|" + calculator.error

            function run(): int {
                calculator.insert("1/3");
                if (shown !== "1÷3|0.333333333333|") return 1;
                calculator.equals();
                calculator.insert("*3");
                if (shown !== "0.333333333333×3|1|") return 2;
                calculator.backspace();
                calculator.equals();
                if (shown !== "0.333333333333×||Incomplete expression") return 3;
                calculator.clear();
                return shown === "||" ? 0 : 4;
            }

            Component.onCompleted: Qt.callLater(() => Qt.exit(run()))
        }
    "#;

    #[test]
    fn qml_drives_the_calculator() {
        let mut app = QCoreApplication::new();
        let mut engine = QQmlApplicationEngine::new();
        engine
            .pin_mut()
            .on_object_creation_failed(|_, _| panic!("the test QML did not load"))
            .release();
        engine
            .pin_mut()
            .load_data(&QByteArray::from(SCRIPT), &QUrl::default());
        assert_eq!(app.pin_mut().exec(), 0);
    }
}
