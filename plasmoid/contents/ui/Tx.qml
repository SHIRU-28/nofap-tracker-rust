import QtQuick
import org.kde.kirigami as Kirigami

Text {
    property bool halo: true
    color: Qt.rgba(1, 1, 1, 0.95)
    font.family: Kirigami.Theme.defaultFont.family
    font.pixelSize: 13
    font.weight: Font.Normal
    // dark halo keeps white text legible over bright parts of the
    // wallpaper shining through the crystal-clear glass
    style: halo ? Text.Outline : Text.Normal
    styleColor: Qt.rgba(0, 0, 0, 0.70)
}
