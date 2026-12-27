import QtQuick
import org.kde.kirigami as Kirigami

Text {
    color: Qt.rgba(0.110, 0.110, 0.118, 0.92)
    font.family: Kirigami.Theme.defaultFont.family
    font.pixelSize: 13
    font.weight: Font.Normal
    // faint halo keeps dark text legible over dark parts of the wallpaper
    // showing through the crystal-clear glass
    style: Text.Outline
    styleColor: Qt.rgba(1, 1, 1, 0.30)
}
