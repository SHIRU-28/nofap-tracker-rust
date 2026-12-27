import QtQuick
import QtQuick.Shapes

Shape {
    id: b
    property color tint: "#34c759"
    property real size: 300
    property real alpha: 0.35
    width: size
    height: size
    ShapePath {
        strokeWidth: -1
        fillColor: "transparent"
        fillGradient: RadialGradient {
            centerX: b.size / 2; centerY: b.size / 2; centerRadius: b.size / 2
            focalX: b.size / 2; focalY: b.size / 2
            GradientStop { position: 0; color: Qt.rgba(b.tint.r, b.tint.g, b.tint.b, b.alpha) }
            GradientStop { position: 1; color: Qt.rgba(b.tint.r, b.tint.g, b.tint.b, 0) }
        }
        PathAngleArc {
            centerX: b.size / 2; centerY: b.size / 2
            radiusX: b.size / 2; radiusY: b.size / 2
            startAngle: 0; sweepAngle: 359.9
        }
    }
}
