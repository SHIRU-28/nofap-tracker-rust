import QtQuick

Item {
    id: vb
    property var app
    property int viewIndex: 0
    readonly property bool active: app ? app.tab === viewIndex : viewIndex === 0
    signal activated()

    z: active ? 1 : 0
    opacity: active ? 1 : 0
    x: active ? 0 : (viewIndex < (app ? app.tab : 0) ? -32 : 32)
    scale: active ? 1 : 0.985
    visible: opacity > 0.01
    enabled: active

    Behavior on opacity { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
    Behavior on x { NumberAnimation { duration: 440; easing.type: Easing.OutQuint } }
    Behavior on scale { NumberAnimation { duration: 440; easing.type: Easing.OutCubic } }
    onActiveChanged: if (active) activated()
}
