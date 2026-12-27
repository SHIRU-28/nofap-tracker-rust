import QtQuick

Glass {
    id: rb
    property string label: ""
    property bool active: false
    property color activeColor: "#ff3b30"
    signal clicked()

    implicitWidth: 34
    implicitHeight: 34
    radius: 17
    hi: 0.25
    rim: 1.15
    tint: active ? Qt.rgba(activeColor.r, activeColor.g, activeColor.b, 0.18)
                : (ma.containsMouse ? Qt.rgba(1, 1, 1, 0.10) : "transparent")
    border.width: 1.5
    border.color: active ? activeColor : Qt.rgba(activeColor.r, activeColor.g, activeColor.b, 0)
    scale: ma.pressed ? 0.88 : (ma.containsMouse ? 1.1 : 1)
    Behavior on scale { NumberAnimation { duration: 180; easing.type: Easing.OutBack } }
    Behavior on border.color { ColorAnimation { duration: 150 } }

    Tx { anchors.centerIn: parent; text: rb.label; font.pixelSize: 17; font.weight: Font.Normal; color: rb.active ? rb.activeColor : "#ffffff" }
    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: rb.clicked() }
}
