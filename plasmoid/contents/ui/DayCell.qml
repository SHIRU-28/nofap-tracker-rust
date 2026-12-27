import QtQuick
import QtQuick.Layouts

Item {
    id: cell
    property var app
    property int dayNum: 1
    property int appearTick: 0
    readonly property string dayState: app ? app.getState(app.displayYear, app.displayMonth, dayNum) : ""
    readonly property bool isToday: app ? (dayNum === app.todayDay && app.displayMonth === app.todayMonth && app.displayYear === app.todayYear) : false

    Layout.fillWidth: true
    Layout.fillHeight: true
    Layout.minimumHeight: 30
    Layout.preferredHeight: 36

    onAppearTickChanged: appear.restart()
    Component.onCompleted: appear.restart()

    Item {
        id: wrap
        anchors.fill: parent

        // contrasting outline so the "today" ring also reads on the light glass
        Rectangle {
            anchors.fill: parent
            anchors.margins: -1.5
            radius: 13.5
            color: "transparent"
            border.width: cell.isToday ? 1 : 0
            border.color: Qt.rgba(0, 0, 0, 0.15)
        }

        Rectangle {
            id: body
            anchors.fill: parent
            radius: 12
            color: cell.dayState === ""
                   ? (ma.containsMouse ? Qt.rgba(1, 1, 1, 0.24) : Qt.rgba(1, 1, 1, 0.16))
                   : (cell.app ? cell.app.stateTint(cell.dayState, ma.containsMouse ? 0.32 : 0.24) : "transparent")
            border.width: cell.isToday ? 2 : 1
            border.color: cell.isToday ? "#34c759"
                          : (cell.dayState === "" || !cell.app ? Qt.rgba(1, 1, 1, 0.35) : cell.app.stateTint(cell.dayState, 0.45))
            scale: ma.pressed ? 0.9 : (ma.containsMouse ? 1.07 : 1)
            Behavior on scale { NumberAnimation { duration: 180; easing.type: Easing.OutBack } }
            Behavior on color { ColorAnimation { duration: 220 } }

            // glass sheen
            Rectangle {
                anchors.fill: parent
                anchors.margins: 1
                radius: 11
                gradient: Gradient {
                    GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, cell.dayState === "" ? 0.20 : 0.35) }
                    GradientStop { position: 0.6; color: Qt.rgba(1, 1, 1, 0) }
                }
            }

            Tx {
                anchors.centerIn: parent
                text: cell.dayNum
                font.pixelSize: 14
                font.weight: cell.dayState !== "" ? Font.Medium : Font.Normal
                color: cell.dayState === "" || !cell.app ? Qt.rgba(0.235, 0.235, 0.263, 0.85) : cell.app.stateTextColor(cell.dayState)
            }
            Tx {
                anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 1 }
                text: cell.app ? (cell.app.stateMarks[cell.dayState] || "") : ""
                font.pixelSize: 8
                opacity: 0.85
                color: cell.app ? cell.app.stateTextColor(cell.dayState) : "#1c1c1e"
            }

            MouseArea {
                id: ma
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    if (!cell.app) return
                    cell.app.dayClicked(cell, cell.dayNum)
                    pop.restart()
                }
            }
        }
    }

    SequentialAnimation {
        id: appear
        PropertyAction { target: wrap; property: "opacity"; value: 0 }
        PropertyAction { target: wrap; property: "scale"; value: 0.75 }
        PauseAnimation { duration: cell.dayNum * 14 }
        ParallelAnimation {
            NumberAnimation { target: wrap; property: "opacity"; to: 1; duration: 320 }
            NumberAnimation { target: wrap; property: "scale"; to: 1; duration: 520; easing.type: Easing.OutBack; easing.overshoot: 2 }
        }
    }
    SequentialAnimation {
        id: pop
        NumberAnimation { target: wrap; property: "scale"; to: 0.8; duration: 70 }
        NumberAnimation { target: wrap; property: "scale"; to: 1; duration: 420; easing.type: Easing.OutBack; easing.overshoot: 3 }
    }
}
