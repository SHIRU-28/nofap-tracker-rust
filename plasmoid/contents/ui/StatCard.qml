import QtQuick
import QtQuick.Layouts

Glass {
    id: sc
    property string icon: ""
    property color iconColor: "#34c759"
    property int value: 0
    property string label: ""
    property bool lit: false
    property alias counter: cnt

    Layout.fillWidth: true
    Layout.preferredHeight: 94
    radius: 20
    hi: ma.containsMouse ? 0.30 : 0.20
    tint: ma.containsMouse ? Qt.rgba(0, 0, 0, 0.04) : "transparent"
    border.color: ma.containsMouse ? Qt.rgba(1, 1, 1, 0.22) : Qt.rgba(1, 1, 1, 0.14)
    scale: ma.containsMouse ? 1.04 : 1
    Behavior on scale { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
    Behavior on color { ColorAnimation { duration: 220 } }
    Behavior on border.color { ColorAnimation { duration: 220 } }
    Behavior on hi { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }

    Counter {
        id: cnt
        anchors { left: parent.left; leftMargin: 14; top: parent.top; topMargin: 10 }
        value: sc.value
        font.pixelSize: 30
        font.weight: Font.Medium
    }

    Rectangle {
        anchors { top: parent.top; right: parent.right; topMargin: 11; rightMargin: 10 }
        width: 28; height: 28; radius: 14
        color: Qt.rgba(sc.iconColor.r, sc.iconColor.g, sc.iconColor.b, 0.16)
        border.color: Qt.rgba(sc.iconColor.r, sc.iconColor.g, sc.iconColor.b, 0.30)
        Tx {
            id: ic
            anchors.centerIn: parent
            text: sc.icon
            font.pixelSize: 14
            color: sc.iconColor
        }
    }

    Tx {
        anchors { left: parent.left; leftMargin: 14; bottom: parent.bottom; bottomMargin: 11 }
        text: sc.label
        font.pixelSize: 11
        lineHeight: 0.95
        color: Qt.rgba(1, 1, 1, 0.72)
    }

    // soft breathing outline when this statistic is lit (active streak)
    Rectangle {
        anchors.fill: parent
        radius: sc.radius
        color: "transparent"
        border.width: 1.5
        border.color: Qt.rgba(0.20, 0.78, 0.35, 1.0)
        visible: sc.lit
        opacity: 0.15
        SequentialAnimation on opacity {
            running: sc.lit
            loops: Animation.Infinite
            NumberAnimation { from: 0.15; to: 0.55; duration: 1300; easing.type: Easing.InOutSine }
            NumberAnimation { from: 0.55; to: 0.15; duration: 1300; easing.type: Easing.InOutSine }
        }
    }

    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true }
}
