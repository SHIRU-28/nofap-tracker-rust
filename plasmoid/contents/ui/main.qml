import QtQuick
import QtQuick.Layouts
import org.kde.plasma.plasmoid
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.components as PC
import org.kde.kirigami as Kirigami
import Qt.labs.settings 1.0

PlasmoidItem {
    id: root

    Plasmoid.backgroundHints: PlasmaCore.Types.NoBackground | PlasmaCore.Types.ConfigurableBackground
    toolTipMainText: "NoFap Tracker"
    toolTipSubText: "Current streak: " + currentStreakValue + (currentStreakValue === 1 ? " day" : " days")

    // ---------- palette (Liquid Glass light material, Apple system colors) ----------
    readonly property color cBg: "#ffffff"
    readonly property color cInk: "#ffffff"
    readonly property color cMut: Qt.rgba(1, 1, 1, 0.92)
    readonly property color cLine: Qt.rgba(1, 1, 1, 0.14)
    readonly property color cMint: "#30d158"
    readonly property color cMint2: "#32d74b"
    readonly property color cCoral: "#ff6961"
    readonly property color cAmber: "#ffa726"
    readonly property int goalDays: Math.max(1, Plasmoid.configuration.goalDays || 30)

    // ---------- state ----------
    property var marks: ({})
    // Marks as last loaded/saved — merge base so two widget instances
    // sharing this QSettings category don't overwrite each other's edits.
    property var savedMarks: ({})
    property int displayYear: new Date().getFullYear()
    property int displayMonth: new Date().getMonth()
    property int todayDay: new Date().getDate()
    property int todayMonth: new Date().getMonth()
    property int todayYear: new Date().getFullYear()
    property bool clearMode: false

    property int tab: 0
    property int insightsMode: 0 // 0 = this month, 1 = all time
    property int navTick: 0
    property int navDir: 0

    property int currentStreakValue: 0
    property int bestStreakValue: 0
    property int monthCleanValue: 0

    property Item fxLayer: null

    readonly property var monthNames: ["January","February","March","April","May","June","July","August","September","October","November","December"]
    readonly property var dayNames: ["Sunday","Monday","Tuesday","Wednesday","Thursday","Friday","Saturday"]
    readonly property var shortDays: ["Sun","Mon","Tue","Wed","Thu","Fri","Sat"]

    // Cycle: empty -> clean -> edge -> relapse -> empty
    readonly property var states: ["", "clean", "edge", "relapse"]
    readonly property var stateMarks: ({ "": "", "clean": "\u2713", "edge": "\u2212", "relapse": "\u2717" })

    Settings {
        id: settings
        category: "NoFapTracker"
        property string marksJson: "{}"
        property bool savedClearMode: false
        property int savedInsightsMode: 0
    }

    onInsightsModeChanged: if (settings) settings.savedInsightsMode = insightsMode

    Component.onCompleted: {
        var parsed = {}
        try { parsed = JSON.parse(settings.marksJson) } catch (e) { parsed = {} }
        if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) parsed = {}

        var newMarks = {}, migrated = false
        for (var mk in parsed) {
            var month = parsed[mk]
            if (!month || typeof month !== "object" || Array.isArray(month)) { migrated = true; continue }
            newMarks[mk] = {}
            for (var dk in month) {
                var neu = normalizeState(month[dk])
                newMarks[mk][dk] = neu
                if (neu !== month[dk]) migrated = true
            }
        }
        marks = newMarks
        savedMarks = copyMarks(newMarks)
        clearMode = settings.savedClearMode || false
        insightsMode = settings.savedInsightsMode === 1 ? 1 : 0
        if (migrated) save()
        recalc()
    }

    onExpandedChanged: { if (root.expanded) recalc() }

    Timer {
        interval: 30000
        running: true
        repeat: true
        onTriggered: {
            var now = new Date()
            if (now.getDate() !== todayDay || now.getMonth() !== todayMonth || now.getFullYear() !== todayYear) {
                // Only follow the calendar forward if the user was viewing
                // the old current month (matches the Rust app) — browsing
                // another month must not snap back at midnight.
                var wasViewingCurrent = (displayYear === todayYear && displayMonth === todayMonth)
                todayDay = now.getDate(); todayMonth = now.getMonth(); todayYear = now.getFullYear()
                if (wasViewingCurrent) {
                    displayMonth = todayMonth; displayYear = todayYear; navTick++
                }
                recalc()
            }
        }
    }

    // ---------- data helpers ----------
    function normalizeState(st) {
        if (st === "ok") return "clean"
        if (st === "warn") return "edge"
        if (st === "bad") return "relapse"
        return st
    }
    function copyMarks(src) {
        var o = {}
        for (var k in src) {
            if (src[k] && typeof src[k] === "object") {
                o[k] = {}
                for (var d in src[k]) o[k][d] = src[k][d]
            }
        }
        return o
    }
    function save() {
        // Three-way merge against the stored JSON (mirrors the Rust
        // app's persist_marks): edits another instance made since our
        // load survive; our changes vs the snapshot (incl. deletions)
        // win conflicts.
        var stored = {}
        try {
            var p = JSON.parse(settings.marksJson || "{}")
            if (p && typeof p === "object" && !Array.isArray(p)) stored = p
        } catch (e) { stored = {} }
        var merged = copyMarks(stored)
        for (var mk in savedMarks) {
            for (var dk in savedMarks[mk]) {
                var mv = (marks[mk] && marks[mk][dk] !== undefined) ? marks[mk][dk] : null
                if (mv !== savedMarks[mk][dk]) {
                    if (!merged[mk]) merged[mk] = {}
                    if (mv === null) delete merged[mk][dk]
                    else merged[mk][dk] = mv
                }
            }
        }
        for (var mk2 in marks) {
            for (var dk2 in marks[mk2]) {
                var was = savedMarks[mk2] && savedMarks[mk2][dk2] !== undefined
                if (!was) {
                    if (!merged[mk2]) merged[mk2] = {}
                    merged[mk2][dk2] = marks[mk2][dk2]
                }
            }
        }
        for (var mk3 in merged) {
            var any = false
            for (var dk3 in merged[mk3]) { any = true; break }
            if (!any) delete merged[mk3]
        }
        marks = merged
        savedMarks = copyMarks(merged)
        settings.marksJson = JSON.stringify(merged)
        settings.savedClearMode = clearMode
        settings.savedInsightsMode = insightsMode
    }
    function dim(y, m) { return new Date(y, m + 1, 0).getDate() }
    function fd(y, m) { return new Date(y, m, 1).getDay() }
    function mKey(y, m) { return y + "-" + m }
    function getState(y, m, d) {
        var mk = mKey(y, m)
        if (!marks[mk]) return ""
        var val = marks[mk][d]
        return normalizeState((val !== undefined && val !== null) ? val : "")
    }
    function setState(y, m, d, st) {
        var mk = mKey(y, m), newMarks = {}
        for (var monthKey in marks) {
            newMarks[monthKey] = {}
            for (var dayKey in marks[monthKey]) newMarks[monthKey][dayKey] = marks[monthKey][dayKey]
        }
        if (st === "") {
            if (newMarks[mk] && newMarks[mk][d] !== undefined) {
                delete newMarks[mk][d]
                var hasDays = false
                for (var tk in newMarks[mk]) { hasDays = true; break }
                if (!hasDays) delete newMarks[mk]
            }
        } else {
            if (!newMarks[mk]) newMarks[mk] = {}
            newMarks[mk][d] = st
        }
        marks = newMarks
        save()
        recalc()
    }
    function nextState(cur) { return states[(states.indexOf(cur) + 1) % states.length] }

    function dayClickedAt(item, y, m, d) {
        var nx = clearMode ? "" : nextState(getState(y, m, d))
        setState(y, m, d, nx)
        if (nx !== "") burst(item, stateColor(nx), nx === "clean" ? 12 : 8)
        return nx
    }
    function dayClicked(item, d) {
        return dayClickedAt(item, displayYear, displayMonth, d)
    }
    function toggleClear() { clearMode = !clearMode; save() }

    function changeMonth(delta) {
        var m = displayMonth + delta, y = displayYear
        if (m < 0) { m = 11; y-- } else if (m > 11) { m = 0; y++ }
        navDir = delta; displayYear = y; displayMonth = m
        navTick++
        recalc()
    }
    function goToday() {
        navDir = (displayYear * 12 + displayMonth < todayYear * 12 + todayMonth) ? 1 : -1
        displayYear = todayYear; displayMonth = todayMonth
        navTick++
        recalc()
    }

    function stateColor(st) {
        if (st === "clean") return cMint
        if (st === "edge") return cAmber
        if (st === "relapse") return cCoral
        return cInk
    }
    // Bright variants for text on the crystal tints.
    function stateTextColor(st) {
        if (st === "clean") return "#4be07a"
        if (st === "edge") return "#ffb340"
        if (st === "relapse") return "#ff6961"
        return cInk
    }
    function stateTint(st, a) {
        if (st === "") return "transparent"
        var c = stateColor(st)
        return Qt.rgba(c.r, c.g, c.b, a)
    }

    function recalc() {
        var streak = 0, cy = todayYear, cm = todayMonth, cd = todayDay
        while (true) {
            var s = getState(cy, cm, cd)
            if (s === "clean") streak++
            else if (s === "relapse" || s === "edge") break
            else if (cd !== todayDay || cm !== todayMonth || cy !== todayYear) break
            cd--
            if (cd < 1) { cm--; if (cm < 0) { cm = 11; cy-- } cd = dim(cy, cm) }
            if (streak > 3650) break
        }

        var best = 0, run = 0, monthKeys = []
        for (var mk in marks) {
            if (!marks[mk] || typeof marks[mk] !== "object") continue
            var mp = mk.split("-")
            if (mp.length !== 2) continue
            var my = parseInt(mp[0]), mm = parseInt(mp[1])
            if (!isFinite(my) || !isFinite(mm) || mm < 0 || mm > 11) continue
            monthKeys.push(mk)
        }
        monthKeys.sort(function (a, b) {
            var ap = a.split("-"), bp = b.split("-")
            if (parseInt(ap[0]) !== parseInt(bp[0])) return parseInt(ap[0]) - parseInt(bp[0])
            return parseInt(ap[1]) - parseInt(bp[1])
        })
        if (monthKeys.length > 0) {
            var fp = monthKeys[0].split("-"), lp = monthKeys[monthKeys.length - 1].split("-")
            var y = parseInt(fp[0]), m = parseInt(fp[1]), endY = parseInt(lp[0]), endM = parseInt(lp[1])
            while (true) {
                var n = dim(y, m)
                for (var d = 1; d <= n; d++) {
                    if (getState(y, m, d) === "clean") { run++; if (run > best) best = run } else run = 0
                }
                if (y === endY && m === endM) break
                m++; if (m > 11) { m = 0; y++ }
            }
        }

        var cleanCount = 0, total = dim(displayYear, displayMonth)
        for (var q = 1; q <= total; q++) if (getState(displayYear, displayMonth, q) === "clean") cleanCount++

        currentStreakValue = streak
        bestStreakValue = best
        monthCleanValue = cleanCount
    }

    // ---------- particle burst ----------
    function burst(item, col, n) {
        if (!fxLayer) return
        var c = item.mapToItem(fxLayer, item.width / 2, item.height / 2)
        for (var i = 0; i < n; i++) {
            var a = Math.PI * 2 * i / n + Math.random() * 0.6
            var dd = 26 + Math.random() * 32
            particle.createObject(fxLayer, {
                x: c.x - 3, y: c.y - 3,
                endX: c.x - 3 + Math.cos(a) * dd,
                endY: c.y - 3 + Math.sin(a) * dd,
                pColor: col
            })
        }
    }
    Component {
        id: particle
        Rectangle {
            id: p
            property real endX: 0
            property real endY: 0
            property color pColor: "white"
            width: 6; height: 6; radius: 3; color: pColor
            ParallelAnimation {
                running: true
                NumberAnimation { target: p; property: "x"; to: p.endX; duration: 700; easing.type: Easing.OutCubic }
                NumberAnimation { target: p; property: "y"; to: p.endY; duration: 700; easing.type: Easing.OutCubic }
                NumberAnimation { target: p; property: "opacity"; to: 0; duration: 700 }
                NumberAnimation { target: p; property: "scale"; to: 0.2; duration: 700 }
                onFinished: p.destroy()
            }
        }
    }

    // ---------- panel icon ----------
    compactRepresentation: Item {
        implicitWidth: 26
        implicitHeight: 26
        Layout.minimumWidth: 26
        Layout.minimumHeight: 26
        Layout.preferredWidth: 26
        Layout.preferredHeight: 26

        readonly property string todayState: root.getState(root.todayYear, root.todayMonth, root.todayDay)

        PC.Label {
            anchors.centerIn: parent
            text: root.stateMarks[parent.todayState] || "\u25CB"
            font.pointSize: 17
            font.weight: Font.Medium
            color: parent.todayState ? root.stateColor(parent.todayState) : Kirigami.Theme.textColor
        }
        PC.Label {
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.margins: 2
            text: root.currentStreakValue
            font.pointSize: 8
            font.weight: Font.Medium
            color: Kirigami.Theme.textColor
            opacity: 0.7
        }
    }

    // ---------- the widget ----------
    fullRepresentation: Item {
        id: full
        Layout.minimumWidth: 360
        Layout.minimumHeight: 600
        Layout.preferredWidth: 380
        Layout.preferredHeight: 620

        Component.onCompleted: { root.fxLayer = fx; cardIn.restart(); sweepIn.restart() }

        // entry: card settles in with a soft spring scale/fade
        ParallelAnimation {
            id: cardIn
            NumberAnimation { target: card; property: "opacity"; from: 0; to: 1; duration: 380; easing.type: Easing.OutCubic }
            NumberAnimation { target: card; property: "scale"; from: 0.97; to: 1; duration: 480; easing.type: Easing.OutBack; easing.overshoot: 1.2 }
        }

        Item {
            id: card
            anchors.fill: parent
            transformOrigin: Item.Center
            opacity: 0

            // crystal-clear glass panel — transparent, defined by its specular rim
            Glass {
                anchors.fill: parent
                radius: 26
                hi: 0.38
                rim: 1.15
                dim: 0.47
                tint: "transparent"
            }

            // liquid light sweep across the glass on entry
            Rectangle {
                id: entrySweep
                width: parent.width * 0.45
                height: parent.height * 0.5
                y: parent.height * 0.25
                x: -width
                rotation: -14
                opacity: 0
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0) }
                    GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.14) }
                    GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0) }
                }
            }

            SequentialAnimation {
                id: sweepIn
                ParallelAnimation {
                    NumberAnimation { target: entrySweep; property: "x"; from: -entrySweep.width; to: card.width + 40; duration: 1100; easing.type: Easing.OutCubic }
                    NumberAnimation { target: entrySweep; property: "opacity"; from: 0; to: 0.9; duration: 250; easing.type: Easing.OutCubic }
                }
                NumberAnimation { target: entrySweep; property: "opacity"; to: 0; duration: 350; easing.type: Easing.InCubic }
            }

            // ===== content =====
            Item {
                id: stage
                clip: true
                anchors { left: parent.left; right: parent.right; top: parent.top; bottom: dock.top; bottomMargin: 4 }
                CalendarView   { app: root; viewIndex: 0; width: stage.width; height: stage.height }
                InsightsView   { app: root; viewIndex: 1; width: stage.width; height: stage.height }
                MilestonesView { app: root; viewIndex: 2; width: stage.width; height: stage.height }
            }

            // floating glass dock
            Glass {
                id: dock
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 14 }
                height: 52
                radius: 24
                hi: 0.38
                rim: 1.3
                dim: 0.48
                tint: "transparent"

                Rectangle {
                    y: 7
                    x: pill.x
                    width: pill.width
                    height: pill.height
                    radius: 16
                    color: Qt.rgba(0, 0, 0, 0.14)
                }

                Rectangle {
                    id: pill
                    y: 5
                    height: dock.height - 10
                    width: (dock.width - 10) / 3
                    radius: 16
                    x: 5 + root.tab * width
                    border.width: 1
                    border.color: Qt.rgba(1, 1, 1, 0.45)
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: Qt.rgba(1, 1, 1, 0.92) }
                        GradientStop { position: 1; color: Qt.rgba(1, 1, 1, 0.78) }
                    }
                    Behavior on x { NumberAnimation { duration: 540; easing.type: Easing.OutBack; easing.overshoot: 1.4 } }
                    Behavior on width { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
                    Rectangle {
                        anchors.fill: parent; anchors.margins: 1; radius: 15
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.42) }
                            GradientStop { position: 0.55; color: Qt.rgba(1, 1, 1, 0) }
                        }
                    }
                }

                Row {
                    x: 5; y: 5
                    Repeater {
                        model: [
                            { label: "Calendar",   icon: "view-calendar" },
                            { label: "Insights",   icon: "office-chart-bar" },
                            { label: "Milestones", icon: "games-highscores" }
                        ]
                        Item {
                            width: (dock.width - 10) / 3
                            height: dock.height - 10
                            readonly property bool on: root.tab === index

                            Rectangle {
                                anchors.fill: parent
                                anchors.margins: 4
                                radius: 14
                                color: tabMa.containsMouse && !parent.on ? Qt.rgba(1, 1, 1, 0.10) : "transparent"
                                Behavior on color { ColorAnimation { duration: 180 } }
                            }

                            Row {
                                anchors.centerIn: parent
                                spacing: 6
                                scale: tabMa.pressed ? 0.94 : (parent.on ? 1.06 : 1)
                                Behavior on scale { NumberAnimation { duration: 200; easing.type: Easing.OutBack; easing.overshoot: 1.6 } }

                                Kirigami.Icon {
                                    width: 16; height: 16
                                    source: modelData.icon
                                    fallback: "emblem-ok"
                                    isMask: true
                                    color: parent.parent.on ? "#1c1c1e" : root.cMut
                                    anchors.verticalCenter: parent.verticalCenter
                                    Behavior on color { ColorAnimation { duration: 250 } }
                                }
                                Tx {
                                    text: modelData.label
                                    font.pixelSize: 12
                                    font.weight: Font.Normal
                                    color: parent.parent.on ? "#1c1c1e" : root.cMut
                                    halo: !parent.parent.on
                                    anchors.verticalCenter: parent.verticalCenter
                                    Behavior on color { ColorAnimation { duration: 250 } }
                                }
                            }
                            MouseArea {
                                id: tabMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.tab = index
                            }
                        }
                    }
                }
            }

            Item { id: fx; anchors.fill: parent; z: 50 }
        }
    }
}
