// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls as Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import io.github.alsaghir.kalkrs

Kirigami.ApplicationWindow {
    id: root

    title: "kalk-rs"
    width: Kirigami.Units.gridUnit * 20
    height: Kirigami.Units.gridUnit * 12

    Calculator {
        id: calculator
    }

    pageStack.initialPage: Kirigami.Page {
        title: root.title

        ColumnLayout {
            anchors.fill: parent

            Controls.TextField {
                Layout.fillWidth: true
                focus: true
                horizontalAlignment: Text.AlignRight
                // Keys go through the calculator, which decides what they do.
                readOnly: true
                text: calculator.text

                Keys.onPressed: event => {
                    switch (event.key) {
                    case Qt.Key_Return:
                    case Qt.Key_Enter:
                    case Qt.Key_Equal:
                        calculator.equals();
                        break;
                    case Qt.Key_Backspace:
                        calculator.backspace();
                        break;
                    case Qt.Key_Escape:
                    case Qt.Key_Delete:
                        calculator.clear();
                        break;
                    default:
                        if (event.text === "" || event.modifiers & (Qt.ControlModifier | Qt.AltModifier))
                            return;
                        calculator.insert(event.text);
                    }
                    event.accepted = true;
                }
            }

            Controls.Label {
                Layout.fillWidth: true
                color: calculator.error ? Kirigami.Theme.negativeTextColor : Kirigami.Theme.textColor
                horizontalAlignment: Text.AlignRight
                text: calculator.error || calculator.preview
            }

            Item {
                Layout.fillHeight: true
            }
        }
    }
}
