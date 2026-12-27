import QtQuick

// Liquid Glass material (iOS-style): frosted translucent white body,
// specular top edge, diagonal light sweep, refraction rim and a soft
// bottom inner shade. Plasma 6 QML exposes no backdrop-blur element for
// plasmoids, so the frosting is built from layered tints and gradients
// over the (translucent) desktop surface, like the original widget.
Rectangle {
    id: g
    property real hi: 0.35
    property color tint: "transparent"

    gradient: Gradient {
        orientation: Gradient.Vertical
        GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.20 + g.hi * 0.40) }
        GradientStop { position: 0.45; color: Qt.rgba(1, 1, 1, 0.24) }
        GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0.18) }
    }
    border.width: 1
    border.color: Qt.rgba(1, 1, 1, 0.50)

    // coloured glass layer (transparent by default)
    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: Math.max(0, g.radius - 1)
        color: g.tint
        Behavior on color { ColorAnimation { duration: 160 } }
    }

    // top sheen (frosted highlight fading down the upper half)
    Rectangle {
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 1 }
        height: parent.height * 0.55
        radius: Math.max(0, g.radius - 1)
        gradient: Gradient {
            orientation: Gradient.Vertical
            GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, g.hi * 0.35) }
            GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.03) }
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
            GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.15) }
            GradientStop { position: 1.0; color: Qt.rgba(1, 1, 1, 0) }
        }
    }

    // specular top edge — the bright rim that sells the glass
    Rectangle {
        anchors { left: parent.left; right: parent.right; top: parent.top }
        anchors.leftMargin: Math.max(6, g.radius * 0.7)
        anchors.rightMargin: Math.max(6, g.radius * 0.7)
        anchors.topMargin: 1.5
        height: 1
        color: Qt.rgba(1, 1, 1, 0.95)
    }

    // refraction rim along the bottom inner edge
    Rectangle {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        anchors.leftMargin: Math.max(6, g.radius * 0.7)
        anchors.rightMargin: Math.max(6, g.radius * 0.7)
        anchors.bottomMargin: 1.5
        height: 1
        color: Qt.rgba(0, 0, 0, 0.08)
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
            GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.05) }
        }
    }
}
