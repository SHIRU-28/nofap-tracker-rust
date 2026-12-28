import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2

ViewBase {
    id: ins

    // 0 = selected month, 1 = all time
    readonly property int timeMode: app ? app.insightsMode : 0
    property int enterTick: 0
    property real donutDraw: 0
    property real radarGrow: 0
    property real barsGrow: 0
    property real momentumDraw: 0
    property bool cardsIn: false

    // ---- data ----
    // Everything the view shows is derived from the root app's marks.
    readonly property var stats: {
        var s = {
            clean: 0, edge: 0, relapse: 0, total: 0, pct: 0,
            radarClean: [0, 0, 0, 0, 0, 0, 0],
            radarEdge: [0, 0, 0, 0, 0, 0, 0],
            radarRelapse: [0, 0, 0, 0, 0, 0, 0],
            radarMax: 1,
            relapseMax: 1,
            momentum: [],
            heat: [],
            heatLabel: "",
            best: 0,
            vulnerable: "None"
        }
        if (!app || !app.marks) return s

        var y = app.displayYear
        var m = app.displayMonth
        var today = new Date(app.todayYear, app.todayMonth, app.todayDay)
        var run = 0
        var best = 0
        var d
        var st
        var i

        var addState = function (state, weekday) {
            if (state === "clean") { s.clean++; s.radarClean[weekday]++ }
            else if (state === "edge") { s.edge++; s.radarEdge[weekday]++ }
            else if (state === "relapse") { s.relapse++; s.radarRelapse[weekday]++ }
        }

        if (ins.timeMode === 1) {
            // ----- all time totals + weekday balance -----
            var keys = []
            for (var mk in app.marks) {
                var month = app.marks[mk]
                if (!month || typeof month !== "object" || Array.isArray(month)) continue
                var parts = mk.split("-")
                if (parts.length !== 2) continue
                var ky = parseInt(parts[0])
                var km = parseInt(parts[1])
                if (!isFinite(ky) || !isFinite(km) || km < 0 || km > 11) continue
                keys.push({ y: ky, m: km })
            }
            keys.sort(function (a, b) { return (a.y * 12 + a.m) - (b.y * 12 + b.m) })

            var prevIndex = -2
            for (i = 0; i < keys.length; i++) {
                var key = keys[i]
                var monthIndex = key.y * 12 + key.m
                if (prevIndex !== -2 && monthIndex !== prevIndex + 1) run = 0
                prevIndex = monthIndex

                var days = app.dim(key.y, key.m)
                for (d = 1; d <= days; d++) {
                    st = app.getState(key.y, key.m, d)
                    if (st === "clean") { run++; if (run > best) best = run }
                    else run = 0
                    if (st !== "") addState(st, new Date(key.y, key.m, d).getDay())
                }
            }
            s.best = best
            s.heatLabel = "Last 32 days"

            // ----- last 32 days for momentum + consistency map -----
            for (i = 31; i >= 0; i--) {
                var dt = new Date(today.getFullYear(), today.getMonth(), today.getDate() - i)
                st = app.getState(dt.getFullYear(), dt.getMonth(), dt.getDate())
                s.momentum.push(st === "clean" ? 1 : (st === "relapse" ? -1 : 0))
                s.heat.push({ state: st, day: dt.getDate(), month: dt.getMonth(), year: dt.getFullYear() })
            }
        } else {
            // ----- selected month -----
            var daysInMonth = app.dim(y, m)
            s.heatLabel = app.monthNames[m]
            for (d = 1; d <= daysInMonth; d++) {
                st = app.getState(y, m, d)
                if (st === "clean") { run++; if (run > best) best = run }
                else run = 0
                if (st !== "") addState(st, new Date(y, m, d).getDay())
                s.momentum.push(st === "clean" ? 1 : (st === "relapse" ? -1 : 0))
                s.heat.push({ state: st, day: d, month: m, year: y })
            }
            s.best = best
        }

        s.total = s.clean + s.edge + s.relapse
        s.pct = s.total > 0 ? Math.round(s.clean * 100 / s.total) : 0

        var mx = 1
        var rmx = 1
        for (i = 0; i < 7; i++) {
            if (s.radarClean[i] > mx) mx = s.radarClean[i]
            if (s.radarEdge[i] > mx) mx = s.radarEdge[i]
            if (s.radarRelapse[i] > mx) mx = s.radarRelapse[i]
            if (s.radarRelapse[i] > rmx) rmx = s.radarRelapse[i]
        }
        s.radarMax = mx
        s.relapseMax = rmx

        var vm = 0
        var vi = 0
        for (i = 0; i < 7; i++) {
            if (s.radarRelapse[i] > vm) { vm = s.radarRelapse[i]; vi = i }
        }
        s.vulnerable = vm > 0 ? (app.dayNames[vi] + "s") : "None"
        return s
    }

    // ---- entrance / redraw choreography (all one-shot) ----
    function playIn() {
        donutAnim.restart()
        radarAnim.restart()
        barsAnim.restart()
        momentumAnim.restart()
        donutPct.replay()
        bestCnt.replay()
        enterTick++
    }

    onActivated: { cardsIn = true; playIn() }
    onActiveChanged: if (!active) cardsIn = false
    onTimeModeChanged: if (active) playIn()
    Component.onCompleted: if (active) { cardsIn = true; playIn() }
    onDonutDrawChanged: donutCanvas.requestPaint()
    onRadarGrowChanged: radarCanvas.requestPaint()
    onMomentumDrawChanged: momentumCanvas.requestPaint()
    onStatsChanged: {
        donutCanvas.requestPaint()
        radarCanvas.requestPaint()
        momentumCanvas.requestPaint()
    }

    NumberAnimation {
        id: donutAnim
        target: ins; property: "donutDraw"
        from: 0; to: 1; duration: 1000; easing.type: Easing.OutCubic
    }
    NumberAnimation {
        id: radarAnim
        target: ins; property: "radarGrow"
        from: 0; to: 1; duration: 1100; easing.type: Easing.OutCubic
    }
    NumberAnimation {
        id: barsAnim
        target: ins; property: "barsGrow"
        from: 0; to: 1; duration: 820; easing.type: Easing.OutCubic
    }
    NumberAnimation {
        id: momentumAnim
        target: ins; property: "momentumDraw"
        from: 0; to: 1; duration: 1050; easing.type: Easing.OutCubic
    }
    QQC2.ScrollView {
        id: scroller
        anchors.fill: parent
        anchors.leftMargin: 20
        anchors.rightMargin: 12
        anchors.topMargin: 20
        anchors.bottomMargin: 8
        clip: true

        // No visible scrollbar — wheel/touchpad scrolling still works via the Flickable
        QQC2.ScrollBar.vertical.policy: QQC2.ScrollBar.AlwaysOff
        QQC2.ScrollBar.horizontal.policy: QQC2.ScrollBar.AlwaysOff

        ColumnLayout {
            width: scroller.availableWidth
            spacing: 18

            // header
            RowLayout {
                Layout.fillWidth: true

                Tx { text: "Insights"; font.pixelSize: 28; font.weight: Font.Medium; color: "#ffffff" }
                Item { Layout.fillWidth: true }

                Glass {
                    Layout.preferredWidth: 150
                    Layout.preferredHeight: 32
                    radius: 10
                    hi: 0.20

                    Rectangle {
                        y: 4
                        height: 26
                        width: 68
                        radius: 9
                        color: Qt.rgba(0, 0, 0, 0.15)
                        x: modeKnob.x
                    }

                    Rectangle {
                        id: modeKnob
                        y: 3
                        height: 26
                        width: 68
                        radius: 9
                        color: Qt.rgba(1, 1, 1, 0.92)
                        border.width: 1
                        border.color: Qt.rgba(1, 1, 1, 0.5)
                        x: ins.timeMode === 0 ? 3 : 77
                        Behavior on x { NumberAnimation { duration: 420; easing.type: Easing.OutBack; easing.overshoot: 1.2 } }
                    }

                    Row {
                        x: 3
                        y: 3
                        Repeater {
                            model: ["This month", "All time"]
                            Item {
                                width: 72
                                height: 26
                                Tx {
                                    anchors.centerIn: parent
                                    text: modelData
                                    font.pixelSize: 11
                                    font.weight: Font.Medium
                                    color: ins.timeMode === index ? "#1c1c1e" : Qt.rgba(1, 1, 1, 0.9)
                                    halo: ins.timeMode !== index
                                    Behavior on color { ColorAnimation { duration: 220 } }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: if (ins.app) ins.app.insightsMode = index
                                }
                            }
                        }
                    }
                }
            }

            // 1. hero donut
            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: 186

                Canvas {
                    id: donutCanvas
                    anchors.centerIn: parent
                    width: 168
                    height: 168

                    onPaint: {
                        var ctx = getContext("2d")
                        ctx.clearRect(0, 0, width, height)

                        var cx = width / 2
                        var cy = height / 2
                        var r = width / 2 - 12
                        var total = ins.stats.clean + ins.stats.edge + ins.stats.relapse

                        // empty track
                        ctx.beginPath()
                        ctx.arc(cx, cy, r, 0, Math.PI * 2)
                        ctx.strokeStyle = Qt.rgba(1, 1, 1, 0.12)
                        ctx.lineWidth = 14
                        ctx.stroke()

                        if (total <= 0) return

                        var segs = [
                            { val: ins.stats.clean, col: "#30d158" },
                            { val: ins.stats.edge, col: "#ffa726" },
                            { val: ins.stats.relapse, col: "#ff6961" }
                        ]
                        var start = -Math.PI / 2
                        var gap = 0.045
                        ctx.lineCap = "round"

                        for (var i = 0; i < segs.length; i++) {
                            var frac = segs[i].val / total
                            var sweep = frac * Math.PI * 2 * ins.donutDraw
                            if (segs[i].val > 0 && sweep > gap) {
                                ctx.beginPath()
                                ctx.arc(cx, cy, r, start + gap / 2, start + sweep - gap / 2)
                                ctx.strokeStyle = segs[i].col
                                ctx.lineWidth = 14
                                ctx.stroke()
                            }
                            start += frac * Math.PI * 2
                        }
                    }
                }

                Column {
                    anchors.centerIn: parent
                    spacing: 0
                    Counter {
                        id: donutPct
                        anchors.horizontalCenter: parent.horizontalCenter
                        // With nothing logged, "0% CLEAN" would read as a
                        // measured result — show the neutral empty state.
                        visible: ins.stats.total > 0
                        value: ins.stats.pct
                        suffix: "%"
                        font.pixelSize: 36
                        font.weight: Font.Medium
                        color: "#ffffff"
                    }
                    Tx {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: ins.stats.total > 0 ? "CLEAN" : "No days tracked yet"
                        font.pixelSize: ins.stats.total > 0 ? 10 : 13
                        font.weight: Font.Medium
                        font.letterSpacing: ins.stats.total > 0 ? 1.5 : 0
                        color: Qt.rgba(1, 1, 1, 0.9)
                    }
                    Tx {
                        anchors.horizontalCenter: parent.horizontalCenter
                        visible: ins.stats.total === 0
                        text: "MARK A DAY TO BEGIN"
                        font.pixelSize: 8
                        font.weight: Font.Medium
                        font.letterSpacing: 1.2
                        color: Qt.rgba(1, 1, 1, 0.65)
                    }
                }
            }

            // 2. weekly balance radar
            Glass {
                Layout.fillWidth: true
                Layout.preferredHeight: 252
                radius: 20
                hi: 0.20

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 2

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Tx { text: "Weekly balance"; font.pixelSize: 13; font.weight: Font.Medium; color: "#ffffff" }
                        Item { Layout.fillWidth: true }
                        Repeater {
                            model: [
                                { label: "Clean", col: "#30d158" },
                                { label: "Edge", col: "#ffa726" },
                                { label: "Relapse", col: "#ff6961" }
                            ]
                            Row {
                                spacing: 4
                                Rectangle { width: 6; height: 6; radius: 3; color: modelData.col; anchors.verticalCenter: parent.verticalCenter }
                                Tx { text: modelData.label; font.pixelSize: 10; font.weight: Font.Medium; color: "#ffffff"; anchors.verticalCenter: parent.verticalCenter }
                            }
                        }
                    }

                    Canvas {
                        id: radarCanvas
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        onWidthChanged: requestPaint()
                        onHeightChanged: requestPaint()

                        onPaint: {
                            var ctx = getContext("2d")
                            ctx.clearRect(0, 0, width, height)

                            var cx = width / 2
                            var cy = height / 2
                            var r = Math.min(width, height) / 2 - 24
                            if (r <= 8) return

                            var labels = ["S", "M", "T", "W", "T", "F", "S"]
                            var i
                            var a

                            // web
                            var rings = [0.25, 0.5, 0.75, 1.0]
                            for (var ri = 0; ri < rings.length; ri++) {
                                ctx.beginPath()
                                for (i = 0; i < 7; i++) {
                                    a = (i / 7) * Math.PI * 2 - Math.PI / 2
                                    var px = cx + Math.cos(a) * r * rings[ri]
                                    var py = cy + Math.sin(a) * r * rings[ri]
                                    if (i === 0) ctx.moveTo(px, py)
                                    else ctx.lineTo(px, py)
                                }
                                ctx.closePath()
                                ctx.strokeStyle = Qt.rgba(1, 1, 1, ri === rings.length - 1 ? 0.20 : 0.12)
                                ctx.lineWidth = 1
                                ctx.stroke()
                            }

                            // axes
                            ctx.strokeStyle = Qt.rgba(1, 1, 1, 0.15)
                            for (i = 0; i < 7; i++) {
                                a = (i / 7) * Math.PI * 2 - Math.PI / 2
                                ctx.beginPath()
                                ctx.moveTo(cx, cy)
                                ctx.lineTo(cx + Math.cos(a) * r, cy + Math.sin(a) * r)
                                ctx.stroke()
                            }

                            // polygons (shared scale so the three series are comparable)
                            var maxV = ins.stats.radarMax
                            var drawPoly = function (data, strokeCol, fillCol) {
                                ctx.beginPath()
                                for (var j = 0; j < 7; j++) {
                                    var aa = (j / 7) * Math.PI * 2 - Math.PI / 2
                                    var val = Math.min(1, (data[j] / maxV) * ins.radarGrow)
                                    var qx = cx + Math.cos(aa) * r * val
                                    var qy = cy + Math.sin(aa) * r * val
                                    if (j === 0) ctx.moveTo(qx, qy)
                                    else ctx.lineTo(qx, qy)
                                }
                                ctx.closePath()
                                ctx.fillStyle = fillCol
                                ctx.fill()
                                ctx.strokeStyle = strokeCol
                                ctx.lineWidth = 1.5
                                ctx.lineJoin = "round"
                                ctx.stroke()
                            }

                            drawPoly(ins.stats.radarRelapse, "#ff6961", Qt.rgba(1, 0.23, 0.23, 0.18))
                            drawPoly(ins.stats.radarEdge, "#ffa726", Qt.rgba(1, 0.62, 0.04, 0.14))
                            drawPoly(ins.stats.radarClean, "#30d158", Qt.rgba(0.20, 0.78, 0.35, 0.22))

                            // weekday initials
                            ctx.font = "bold 11px sans-serif"
                            ctx.fillStyle = Qt.rgba(1, 1, 1, 0.95)
                            ctx.textAlign = "center"
                            ctx.textBaseline = "middle"
                            for (i = 0; i < 7; i++) {
                                a = (i / 7) * Math.PI * 2 - Math.PI / 2
                                ctx.fillText(labels[i], cx + Math.cos(a) * (r + 14), cy + Math.sin(a) * (r + 14))
                            }
                        }
                    }
                }
            }

            // 3. relapse risk bars
            Glass {
                Layout.fillWidth: true
                Layout.preferredHeight: 184
                radius: 20
                hi: 0.20

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        Tx { text: "Relapse risk"; font.pixelSize: 13; font.weight: Font.Medium; color: "#ffffff" }
                        Item { Layout.fillWidth: true }
                        Tx {
                            text: ins.timeMode === 1 ? "All time" : ins.stats.heatLabel
                            font.pixelSize: 10
                            color: Qt.rgba(1, 1, 1, 0.9)
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: 6

                        Repeater {
                            model: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10

                                Tx {
                                    text: modelData
                                    font.pixelSize: 10
                                    font.weight: Font.Medium
                                    color: Qt.rgba(1, 1, 1, 0.9)
                                    Layout.preferredWidth: 26
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 6
                                    radius: 3
                                    color: Qt.rgba(1, 1, 1, 0.10)

                                    Rectangle {
                                        height: 6
                                        radius: 3
                                        color: "#ff6961"
                                        width: parent.width * (ins.stats.radarRelapse[index] / ins.stats.relapseMax) * ins.barsGrow
                                    }
                                }

                                Tx {
                                    text: ins.stats.radarRelapse[index]
                                    font.pixelSize: 10
                                    color: "#ffffff"
                                    Layout.preferredWidth: 14
                                    horizontalAlignment: Text.AlignRight
                                }
                            }
                        }
                    }
                }
            }

            // 4. streak momentum
            Glass {
                Layout.fillWidth: true
                Layout.preferredHeight: 132
                radius: 20
                hi: 0.20

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 0

                    RowLayout {
                        Layout.fillWidth: true
                        Tx { text: "Streak momentum"; font.pixelSize: 13; font.weight: Font.Medium; color: "#ffffff" }
                        Item { Layout.fillWidth: true }
                        Tx {
                            text: ins.timeMode === 1 ? "Last 32 days" : ins.stats.heatLabel
                            font.pixelSize: 10
                            color: Qt.rgba(1, 1, 1, 0.9)
                        }
                    }

                    Canvas {
                        id: momentumCanvas
                        Layout.fillWidth: true
                        Layout.fillHeight: true

                        onPaint: {
                            var ctx = getContext("2d")
                            ctx.clearRect(0, 0, width, height)

                            var data = ins.stats.momentum
                            if (!data || data.length < 2) return

                            var stepX = width / (data.length - 1)
                            var midY = height / 2

                            // zero baseline
                            ctx.strokeStyle = Qt.rgba(1, 1, 1, 0.12)
                            ctx.lineWidth = 1
                            for (var gx = 0; gx < width; gx += 9) {
                                ctx.beginPath()
                                ctx.moveTo(gx, midY)
                                ctx.lineTo(Math.min(gx + 4, width), midY)
                                ctx.stroke()
                            }

                            ctx.save()
                            ctx.beginPath()
                            ctx.rect(0, 0, width * ins.momentumDraw, height)
                            ctx.clip()

                            ctx.beginPath()
                            for (var i = 0; i < data.length; i++) {
                                var y = midY - (data[i] * (height * 0.34))
                                if (i === 0) ctx.moveTo(0, y)
                                else ctx.lineTo(i * stepX, y)
                            }
                            ctx.strokeStyle = "#30d158"
                            ctx.lineWidth = 2.5
                            ctx.lineJoin = "round"
                            ctx.lineCap = "round"
                            ctx.stroke()

                            ctx.lineTo(width, height)
                            ctx.lineTo(0, height)
                            ctx.closePath()
                            var grad = ctx.createLinearGradient(0, 0, 0, height)
                            grad.addColorStop(0, Qt.rgba(0.204, 0.780, 0.349, 0.28))
                            grad.addColorStop(1, Qt.rgba(0.204, 0.780, 0.349, 0))
                            ctx.fillStyle = grad
                            ctx.fill()

                            ctx.restore()
                        }
                    }
                }
            }

            // 5. consistency map
            Glass {
                Layout.fillWidth: true
                Layout.preferredHeight: 108
                radius: 20
                hi: 0.20

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        Tx { text: "Consistency map"; font.pixelSize: 13; font.weight: Font.Medium; color: "#ffffff" }
                        Item { Layout.fillWidth: true }
                        Tx { text: ins.stats.heatLabel; font.pixelSize: 10; color: Qt.rgba(1, 1, 1, 0.9) }
                    }

                    Grid {
                        id: heatGrid
                        Layout.fillWidth: true
                        columns: 16
                        rowSpacing: 4
                        columnSpacing: 4

                        Repeater {
                            model: ins.stats.heat

                            Rectangle {
                                id: heatCell
                                readonly property string st: modelData ? modelData.state : ""
                                width: Math.max(8, (heatGrid.width - 15 * 4) / 16)
                                height: width
                                radius: 5
                                color: st === "clean" ? "#30d158"
                                     : st === "edge" ? "#ffa726"
                                     : st === "relapse" ? "#ff6961"
                                     : Qt.rgba(1, 1, 1, 0.12)
                                border.width: 1
                                border.color: st === "" ? Qt.rgba(1, 1, 1, 0.10) : Qt.rgba(1, 1, 1, 0.18)
                                Behavior on color { ColorAnimation { duration: 280 } }

                                Component.onCompleted: cellIn.restart()
                                Connections {
                                    target: ins
                                    function onEnterTickChanged() { cellIn.restart() }
                                }

                                SequentialAnimation {
                                    id: cellIn
                                    PropertyAction { target: heatCell; property: "opacity"; value: 0 }
                                    PropertyAction { target: heatCell; property: "scale"; value: 0.5 }
                                    PauseAnimation { duration: Math.min(index * 12, 300) }
                                    ParallelAnimation {
                                        NumberAnimation { target: heatCell; property: "opacity"; to: 1; duration: 220 }
                                        NumberAnimation { target: heatCell; property: "scale"; to: 1; duration: 380; easing.type: Easing.OutBack; easing.overshoot: 2 }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 6. smart cards
            RowLayout {
                id: smartCards
                Layout.fillWidth: true
                spacing: 10
                opacity: ins.cardsIn ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: 340; easing.type: Easing.OutCubic } }

                Glass {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 92
                    radius: 20
                    hi: 0.20

                    Column {
                        anchors.fill: parent
                        anchors.margins: 14
                        spacing: 2

                        Tx { text: "Best run"; font.pixelSize: 12; font.weight: Font.Medium; color: "#4be07a" }
                        Counter {
                            id: bestCnt
                            value: ins.stats.best
                            font.pixelSize: 26
                            font.weight: Font.Medium
                            color: "#ffffff"
                        }
                        Tx {
                            text: (ins.timeMode === 1 ? "all time" : "this month")
                            font.pixelSize: 11
                            color: Qt.rgba(1, 1, 1, 0.9)
                        }
                    }
                }

                Glass {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 92
                    radius: 20
                    hi: 0.20

                    Column {
                        anchors.fill: parent
                        anchors.margins: 14
                        spacing: 2

                        Tx { text: "Vulnerability"; font.pixelSize: 12; font.weight: Font.Medium; color: "#ff6961" }
                        Tx {
                            text: ins.stats.vulnerable
                            font.pixelSize: 20
                            font.weight: Font.Medium
                            color: "#ffffff"
                        }
                        Tx {
                            text: "Highest risk \u00B7 " + (ins.timeMode === 1 ? "all time" : "this month")
                            font.pixelSize: 11
                            color: Qt.rgba(1, 1, 1, 0.9)
                        }
                    }
                }
            }

            Item { Layout.preferredHeight: 20 }
        }
    }
}
