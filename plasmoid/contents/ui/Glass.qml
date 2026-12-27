import QtQuick

// Dark Liquid Glass material: smoked translucent tint with a soft sheen
// and diagonal light sweep. No hard specular lines — definition comes
// from the tint layering and a faint hairline border only.
Rectangle {
    id: g
    property real hi: 0.35
    property color tint: "transparent"

    gradient: Gradient {
        orientation: Gradient.Vertical
        GradientStop { position: 0.0; color: Qt.rgba(0.15, 0.16, 0.18, 0.52 + g.hi * 0.25) }
        GradientStop { position: 0.45; color: Qt.rgba(0.12, 0.13, 0.15, 0.60) }
        GradientStop { position: 1.0; color: Qt.rgba(0.09, 0.10, 0.12, 0.66) }
    }
    border.width: 1
    border.color: Qt.rgba(1, 1, 1, 0.14)

    // coloured glass layer (transparent by default)
    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: Math.max(0, g.radius - 1)
        color: g.tint
        Behavior on color { ColorAnimation { duration: 160 } }
    }

    // soft top sheen fading down the upper half
    Rectangle {
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 1 }
        height: parent.height * 0.55
        radius: Math.max(0, g.radius - 1)
        gradient: Gradient {
            orientation: Gradient.Vertical
            GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, g.hi * 0.18) }
            GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.02) }
            GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0) }
        }
    }

    // diagonal light sweep across the upper-left (kept inside the bounds)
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
            GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.08) }
            GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0) }
        }
    }

    // subtle bottom shading for thickness
    Rectangle {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        anchors.leftMargin: 1; anchors.rightMargin: 1; anchors.bottomMargin: 1
        height: 14
        radius: Math.max(0, g.radius - 1)
        gradient: Gradient {
            orientation: Gradient.Vertical
            GradientStop { position: 0.0; color: Qt.rgba(0, 0, 0, 0) }
            GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.10) }
        }
    }
}
