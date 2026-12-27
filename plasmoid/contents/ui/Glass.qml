import QtQuick

// Crystal-clear Liquid Glass — Apple's "Clear" variant (WWDC25 session 219):
// permanently transparent material; the wallpaper shines/bends through via
// lensing. Definition comes from a specular rim (bright top edge catching
// light, fading down the sides), a soft top sheen and a diagonal light
// sweep. A whisper of dimming sits behind the bold, bright content so white
// text stays legible over bright backgrounds (the Clear variant's dimming
// layer). Properties: hi = sheen intensity, rim = edge highlight strength,
// dim = legibility dimming, tint = selective coloured-glass layer.
Rectangle {
    id: g
    property real hi: 0.35
    property real rim: 1.0
    property real dim: 0.08
    property color tint: "transparent"

    color: "transparent"
    border.width: 0

    // specular rim: gradient ring left visible by the 1px inset fill below
    gradient: Gradient {
        orientation: Gradient.Vertical
        GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, Math.min(1, 0.68 * g.rim)) }
        GradientStop { position: 0.4; color: Qt.rgba(1, 1, 1, Math.min(1, 0.30 * g.rim)) }
        GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, Math.min(1, 0.18 * g.rim)) }
    }

    // clear fill: barely-there white, the background carries through
    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: Math.max(0, g.radius - 1)
        gradient: Gradient {
            orientation: Gradient.Vertical
            GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.02 + g.hi * 0.04) }
            GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.01) }
            GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0.02) }
        }
    }

    // legibility dimming behind the content
    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: Math.max(0, g.radius - 1)
        gradient: Gradient {
            orientation: Gradient.Vertical
            GradientStop { position: 0.0; color: Qt.rgba(0, 0, 0, g.dim * 0.55) }
            GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, g.dim) }
        }
    }

    // coloured glass layer (transparent by default) — tint selectively
    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: Math.max(0, g.radius - 1)
        color: g.tint
        Behavior on color { ColorAnimation { duration: 160 } }
    }

    // soft top sheen: light pooling along the upper edge
    Rectangle {
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 1 }
        height: parent.height * 0.5
        radius: Math.max(0, g.radius - 1)
        gradient: Gradient {
            orientation: Gradient.Vertical
            GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, g.hi * 0.25) }
            GradientStop { position: 0.55; color: Qt.rgba(1, 1, 1, 0.02) }
            GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0) }
        }
    }

    // diagonal light sweep across the upper-left, clipped to the bounds
    Item {
        anchors.fill: parent
        clip: true

        Rectangle {
            width: parent.width * 0.46
            height: Math.max(8, parent.height * 0.30)
            x: parent.width * 0.05
            y: parent.height * 0.04
            rotation: -16
            radius: height / 2
            opacity: parent.width > 90 ? 0.9 : 0.35
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0) }
                GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.06) }
                GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0) }
            }
        }
    }

    // faint bottom shading for thickness
    Rectangle {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        anchors.leftMargin: 1; anchors.rightMargin: 1; anchors.bottomMargin: 1
        height: 12
        radius: Math.max(0, g.radius - 1)
        gradient: Gradient {
            orientation: Gradient.Vertical
            GradientStop { position: 0.0; color: Qt.rgba(0, 0, 0, 0) }
            GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.05) }
        }
    }
}
