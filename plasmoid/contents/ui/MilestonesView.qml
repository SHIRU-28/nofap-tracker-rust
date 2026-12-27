import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import org.kde.kirigami as Kirigami

ViewBase {
    id: ms
    property int playTick: 0
    property real sweep: 0
    property real hexAngle: 0
    property real barGrow: 0
    readonly property int streak: app ? app.currentStreakValue : 0
    readonly property int goal: app ? app.goalDays : 30
    readonly property real pct: Math.min(streak / goal, 1)
    readonly property var rungs: {
        var g = goal
        var raw = [Math.max(1, Math.round(g * 7 / 30)), Math.max(1, Math.round(g * 14 / 30)), Math.max(1, Math.round(g * 21 / 30)), g]
        var u = []
        for (var i = 0; i < raw.length; i++) if (u.indexOf(raw[i]) < 0) u.push(raw[i])
        return u
    }

    function hexPts(R) {
        var pts = []
        for (var k = 0; k < 6; k++) {
            var a = (-90 + ms.hexAngle + 60 * k) * Math.PI / 180
            pts.push(Qt.point(100 + R * Math.cos(a), 100 + R * Math.sin(a)))
        }
        pts.push(pts[0])
        return pts
    }

    onActivated: {
        playTick++
        hexCount.replay()
        sweepAnim.restart()
        barAnim.restart()
        stageIn.restart()
    }
    onPctChanged: if (active) { sweepAnim.restart(); barAnim.restart() }
    Component.onCompleted: if (active) { hexCount.replay(); sweepAnim.restart(); barAnim.restart(); stageIn.restart() }

    ParallelAnimation {
        id: sweepAnim
        NumberAnimation { target: ms; property: "sweep"; from: 0; to: ms.pct * 359.9; duration: 1400; easing.type: Easing.OutCubic }
        NumberAnimation { target: ms; property: "hexAngle"; from: -24; to: 0; duration: 1400; easing.type: Easing.OutBack; easing.overshoot: 1.2 }
    }
    NumberAnimation { id: barAnim; target: ms; property: "barGrow"; from: 0; to: 1; duration: 950; easing.type: Easing.OutCubic }
    ParallelAnimation {
        id: stageIn
        NumberAnimation { target: stageBox; property: "scale"; from: 0.94; to: 1; duration: 620; easing.type: Easing.OutBack; easing.overshoot: 1.2 }
        NumberAnimation { target: stageBox; property: "opacity"; from: 0; to: 1; duration: 380; easing.type: Easing.OutCubic }
    }

    ColumnLayout {
        anchors { fill: parent; leftMargin: 20; rightMargin: 20; topMargin: 22; bottomMargin: 8 }
        spacing: 0

        Tx { text: "Milestones"; font.pixelSize: 28; font.weight: Font.Medium }

        Item { Layout.fillHeight: true; Layout.maximumHeight: 22 }

        Item {
            id: stageBox
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: 224
            Layout.preferredHeight: 224

            Blob {
                anchors.centerIn: parent
                tint: "#30d158"; size: 270; alpha: ms.streak >= 3 ? 0.30 : 0.1
                Behavior on alpha { NumberAnimation { duration: 500 } }
            }

            Shape {
                anchors.centerIn: parent
                width: 200; height: 200
                scale: 224 / 200
                layer.enabled: true
                layer.samples: 4

                ShapePath {
                    strokeColor: Qt.rgba(1, 1, 1, 0.20); strokeWidth: 7; fillColor: "transparent"
                    PathAngleArc { centerX: 100; centerY: 100; radiusX: 90; radiusY: 90; startAngle: -90; sweepAngle: 359.9 }
                }
                ShapePath {
                    strokeColor: "#30d158"; strokeWidth: 7; fillColor: "transparent"; capStyle: ShapePath.RoundCap
                    PathAngleArc { centerX: 100; centerY: 100; radiusX: 90; radiusY: 90; startAngle: -90; sweepAngle: ms.sweep }
                }
                ShapePath {
                    strokeWidth: -1
                    fillGradient: ConicalGradient {
                        centerX: 100; centerY: 100; angle: ms.hexAngle
                        GradientStop { position: 0.0; color: "#30d158" }
                        GradientStop { position: 0.35; color: "#0a84ff" }
                        GradientStop { position: 0.7; color: "#bf5af2" }
                        GradientStop { position: 1.0; color: "#30d158" }
                    }
                    PathPolyline { path: ms.hexPts(66) }
                }
                // glass face
                ShapePath {
                    strokeWidth: -1
                    fillColor: Qt.rgba(1, 1, 1, 0.35)
                    PathPolyline { path: ms.hexPts(62) }
                }
                ShapePath {
                    strokeWidth: -1
                    fillColor: Qt.rgba(1, 1, 1, 0.10)
                    PathPolyline { path: [Qt.point(100, 38), Qt.point(153.7, 69), Qt.point(46.3, 69), Qt.point(100, 38)] }
                }
            }

            Column {
                anchors.centerIn: parent
                spacing: -2
                Counter {
                    id: hexCount
                    anchors.horizontalCenter: parent.horizontalCenter
                    value: ms.streak
                    font.pixelSize: 50; font.weight: Font.Medium
                    color: "#ffffff"
                }
                Tx { anchors.horizontalCenter: parent.horizontalCenter; text: "DAY STREAK"; font.pixelSize: 9; font.weight: Font.Normal; font.letterSpacing: 1.6; color: Qt.rgba(1, 1, 1, 0.75) }
            }
        }

        Column {
            Layout.alignment: Qt.AlignHCenter
            Layout.topMargin: 2
            spacing: 3
            Tx {
                anchors.horizontalCenter: parent.horizontalCenter
                font.pixelSize: 20; font.weight: Font.Medium
                text: ms.streak >= ms.goal ? ms.goal + "+ Day Streak" : ms.streak + " Day Streak"
            }
            Tx {
                anchors.horizontalCenter: parent.horizontalCenter
                font.pixelSize: 13; font.weight: Font.Normal; color: Qt.rgba(1, 1, 1, 0.74)
                text: ms.streak >= ms.goal ? "Legendary. You did it!" : ms.streak >= Math.round(ms.goal * 2 / 3) ? "Almost there\u2026" : ms.streak > 0 ? "You\u2019re on a roll!" : "Your streak starts today."
            }
        }

        Item { Layout.fillHeight: true; Layout.maximumHeight: 26 }

        RowLayout {
            Layout.fillWidth: true
            spacing: 7
            Repeater {
                model: ms.rungs
                Glass {
                    id: rung
                    readonly property bool got: ms.app ? ms.app.bestStreakValue >= modelData : false
                    Layout.fillWidth: true
                    Layout.preferredHeight: 60
                    radius: 16
                    hi: got ? 0.24 : 0.14
                    tint: got ? Qt.rgba(0.20, 0.78, 0.35, 0.16) : "transparent"
                    rim: got ? 1.3 : 0.9
                    border.width: 1.5
                    border.color: got ? Qt.rgba(0.20, 0.78, 0.35, 0.6) : Qt.rgba(0.20, 0.78, 0.35, 0)
                    Behavior on rim { NumberAnimation { duration: 300; easing.type: Easing.OutCubic } }
                    Behavior on hi { NumberAnimation { duration: 300; easing.type: Easing.OutCubic } }
                    Behavior on border.color { ColorAnimation { duration: 300 } }

                    Column {
                        anchors.centerIn: parent
                        spacing: 4
                        Kirigami.Icon {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: 16; height: 16
                            source: rung.got ? "emblem-ok" : "lock"
                            isMask: true
                            color: rung.got ? "#4be07a" : Qt.rgba(1, 1, 1, 0.78)
                        }
                        Tx { anchors.horizontalCenter: parent.horizontalCenter; text: modelData + " days"; font.pixelSize: 11; font.weight: Font.Normal; color: rung.got ? "#4be07a" : Qt.rgba(1, 1, 1, 0.74) }
                    }
                    SequentialAnimation {
                        id: rungIn
                        PropertyAction { target: rung; property: "scale"; value: 0.7 }
                        PropertyAction { target: rung; property: "opacity"; value: 0 }
                        PauseAnimation { duration: index * 90 + 200 }
                        ParallelAnimation {
                            NumberAnimation { target: rung; property: "scale"; to: 1; duration: 520; easing.type: Easing.OutBack; easing.overshoot: 2 }
                            NumberAnimation { target: rung; property: "opacity"; to: 1; duration: 300 }
                        }
                    }
                    Connections { target: ms; function onPlayTickChanged() { rungIn.restart() } }
                }
            }
        }

        Item { Layout.fillHeight: true; Layout.maximumHeight: 14 }

        Glass {
            Layout.fillWidth: true
            Layout.preferredHeight: 80
            radius: 20

            Column {
                anchors { left: parent.left; leftMargin: 16; top: parent.top; topMargin: 13 }
                spacing: 2
                Tx { text: "Your goal"; font.pixelSize: 14; font.weight: Font.Normal }
                Tx { text: "Reach a " + ms.goal + " day streak"; font.pixelSize: 12; font.weight: Font.Normal; color: Qt.rgba(1, 1, 1, 0.74) }
            }
            Row {
                anchors { right: parent.right; rightMargin: 16; top: parent.top; topMargin: 10 }
                spacing: 2
                Tx { text: Math.min(ms.streak, ms.goal); font.pixelSize: 24; font.weight: Font.Medium }
                Tx { text: "/ " + ms.goal; font.pixelSize: 14; font.weight: Font.Normal; color: Qt.rgba(1, 1, 1, 0.74); y: 9 }
            }
            Rectangle {
                id: track
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 16; rightMargin: 16; bottomMargin: 13 }
                height: 6; radius: 3
                color: Qt.rgba(1, 1, 1, 0.35)
                Rectangle {
                    height: parent.height; radius: 3
                    width: parent.width * ms.pct * ms.barGrow
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: "#30d158" }
                        GradientStop { position: 1; color: "#30d158" }
                    }
                }
            }
        }

        Item { Layout.fillHeight: true }
    }
}
