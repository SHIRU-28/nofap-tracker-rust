import QtQuick
import QtQuick.Layouts

ViewBase {
    id: cal
    property int appearTick: 0

    readonly property bool viewingCurrentMonth: app
        ? (displayYear === todayYear && displayMonth === todayMonth)
        : true

    function replay() {
        appearTick++
        sCur.counter.replay(); sBest.counter.replay(); sMonth.counter.replay()
    }
    onActivated: replay()

    Connections {
        target: cal.app
        function onNavTickChanged() {
            cal.appearTick++
            slideAnim.restart()
            headAnim.restart()
        }
    }

    ColumnLayout {
        anchors { fill: parent; leftMargin: 20; rightMargin: 20; topMargin: 22; bottomMargin: 8 }
        spacing: 0

        // header
        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            ColumnLayout {
                id: titleCol
                spacing: -2
                transformOrigin: Item.Left
                Tx { text: cal.app ? cal.app.monthNames[cal.app.displayMonth] : ""; font.pixelSize: 30; font.weight: Font.Medium }
                Tx { text: cal.app ? cal.app.displayYear : ""; font.pixelSize: 13; font.weight: Font.Normal; color: Qt.rgba(0.235, 0.235, 0.263, 0.72) }
            }
            Item { Layout.fillWidth: true }

            Glass {
                id: todayBtn
                enabled: cal.app ? !cal.viewingCurrentMonth : false
                implicitWidth: 56; implicitHeight: 34; radius: 17
                opacity: enabled ? 1 : 0
                tint: Qt.rgba(0.20, 0.78, 0.35, 0.16)
                border.color: Qt.rgba(0.20, 0.78, 0.35, 0.55)
                scale: enabled ? (tma.pressed ? 0.92 : 1) : 0.9
                Behavior on opacity { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
                Behavior on scale { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
                Tx { anchors.centerIn: parent; text: "Today"; font.pixelSize: 12; font.weight: Font.Normal; color: "#248a3d" }
                MouseArea { id: tma; anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: cal.app.goToday() }
            }
            RoundBtn {
                label: "\u232B"
                active: cal.app ? cal.app.clearMode : false
                onClicked: cal.app.toggleClear()
            }
            RoundBtn { label: "\u2039"; onClicked: cal.app.changeMonth(-1) }
            RoundBtn { label: "\u203A"; onClicked: cal.app.changeMonth(1) }
        }

        Item { Layout.preferredHeight: 14 }

        // weekday letters
        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Repeater {
                model: 7
                Item {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.minimumWidth: 0
                    Layout.maximumWidth: Number.POSITIVE_INFINITY
                    implicitHeight: wdTx.implicitHeight
                    Tx {
                        id: wdTx
                        anchors.centerIn: parent
                        text: "SMTWTFS"[index]
                        font.pixelSize: 11; font.weight: Font.Normal; font.letterSpacing: 1
                        color: Qt.rgba(0.235, 0.235, 0.263, 0.72)
                    }
                }
            }
        }
        Item { Layout.preferredHeight: 8 }

        // grid (stretches to fill, so 5-row months have no hole)
        Item {
            id: holder
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 180

            Item {
                id: slider
                width: holder.width
                height: holder.height

                GridLayout {
                    anchors.fill: parent
                    columns: 7
                    rowSpacing: 5
                    columnSpacing: 6

                    Repeater {
                        model: cal.app ? cal.app.fd(cal.app.displayYear, cal.app.displayMonth) : 0
                        Item { Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredHeight: 36 }
                    }
                    Repeater {
                        model: cal.app ? cal.app.dim(cal.app.displayYear, cal.app.displayMonth) : 0
                        DayCell { app: cal.app; dayNum: index + 1; appearTick: cal.appearTick }
                    }
                }
            }
        }

        // this week (glass strip)
        Glass {
            Layout.fillWidth: true
            Layout.topMargin: 10
            Layout.preferredHeight: 44
            radius: 22

            RowLayout {
                anchors { fill: parent; leftMargin: 16; rightMargin: 12 }
                spacing: 4
                Tx { text: "This week"; font.pixelSize: 12; font.weight: Font.Normal; color: Qt.rgba(0.235, 0.235, 0.263, 0.72) }
                Item { Layout.fillWidth: true }
                Repeater {
                    model: 7
                    Item {
                        id: wd
                        readonly property var dt: {
                            if (!cal.app) return new Date()
                            var d = new Date(cal.app.todayYear, cal.app.todayMonth, cal.app.todayDay)
                            d.setDate(d.getDate() - d.getDay() + index)
                            return d
                        }
                        readonly property string st: cal.app ? cal.app.getState(dt.getFullYear(), dt.getMonth(), dt.getDate()) : ""
                        readonly property bool isToday: cal.app ? (dt.getDate() === cal.app.todayDay && dt.getMonth() === cal.app.todayMonth && dt.getFullYear() === cal.app.todayYear) : false
                        readonly property string wdLabel: "SMTWTFS"[index]

                        Layout.preferredWidth: 26; Layout.preferredHeight: 26

                        // contrasting outline so "today" stays visible on light glass
                        Rectangle {
                            anchors.centerIn: parent
                            width: 26; height: 26; radius: 13
                            color: "transparent"
                            border.width: wd.isToday ? 1 : 0
                            border.color: Qt.rgba(0, 0, 0, 0.15)
                        }

                        Rectangle {
                            id: wdDot
                            anchors.centerIn: parent
                            width: 24; height: 24; radius: 12
                            color: wd.st === ""
                                   ? (wd.isToday ? Qt.rgba(1, 1, 1, 0.22) : Qt.rgba(1, 1, 1, 0.12))
                                   : cal.app.stateColor(wd.st)
                            border.width: wd.isToday ? 2 : 0.5
                            border.color: wd.isToday ? "#1c1c1e" : Qt.rgba(1, 1, 1, 0.40)
                            scale: ma.pressed ? 0.86 : (ma.containsMouse ? 1.08 : 1)
                            Behavior on scale { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
                            Behavior on color { ColorAnimation { duration: 250 } }

                            Tx {
                                anchors.centerIn: parent
                                text: wd.wdLabel
                                font.pixelSize: 10; font.weight: Font.Medium
                                color: wd.st === ""
                                       ? (wd.isToday ? "#1c1c1e" : Qt.rgba(0.235, 0.235, 0.263, 0.72))
                                       : "#ffffff"
                            }
                        }

                        MouseArea {
                            id: ma
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (!cal.app) return
                                cal.app.dayClickedAt(wd, wd.dt.getFullYear(), wd.dt.getMonth(), wd.dt.getDate())
                            }
                        }
                    }
                }
            }
        }

        // stats
        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: 10
            spacing: 8
            StatCard { id: sCur;   icon: "\uD83D\uDD25"; iconColor: "#ff9a4d"; value: cal.app ? cal.app.currentStreakValue : 0; label: "Current\nstreak"; lit: cal.app ? cal.app.currentStreakValue > 0 : false }
            StatCard { id: sBest;  icon: "\uD83C\uDFC6"; iconColor: "#ff9500"; value: cal.app ? cal.app.bestStreakValue : 0; label: "Best\nstreak" }
            StatCard {
                id: sMonth
                icon: "\u2713"; iconColor: "#248a3d"
                value: cal.app ? cal.app.monthCleanValue : 0
                label: cal.app
                       ? ("Clean days\n" + (cal.viewingCurrentMonth ? "this month" : "in " + cal.app.monthNames[cal.app.displayMonth]))
                       : "Clean days"
            }
        }
    }

    ParallelAnimation {
        id: slideAnim
        NumberAnimation { target: slider; property: "opacity"; from: 0.4; to: 1; duration: 330; easing.type: Easing.OutCubic }
        NumberAnimation { target: slider; property: "x"; from: 26 * (cal.app ? cal.app.navDir : 0); to: 0; duration: 460; easing.type: Easing.OutQuint }
    }
    ParallelAnimation {
        id: headAnim
        NumberAnimation { target: titleCol; property: "opacity"; from: 0; to: 1; duration: 330; easing.type: Easing.OutCubic }
        NumberAnimation { target: titleCol; property: "scale"; from: 0.92; to: 1; duration: 460; easing.type: Easing.OutQuint }
    }
}
