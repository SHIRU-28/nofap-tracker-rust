import QtQuick

Tx {
    id: c
    property int value: 0
    property real shown: 0
    property string suffix: ""
    text: Math.round(shown) + suffix
    Behavior on shown { id: bh; NumberAnimation { duration: 650; easing.type: Easing.OutCubic } }
    onValueChanged: shown = value
    Component.onCompleted: shown = value
    function replay() { bh.enabled = false; shown = 0; bh.enabled = true; shown = value }
}
