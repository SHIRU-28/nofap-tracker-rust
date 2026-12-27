import QtQuick
import org.kde.kirigami as Kirigami

Text {
    color: Qt.rgba(1, 1, 1, 0.95)
    font.family: Kirigami.Theme.defaultFont.family
    font.pixelSize: 13
    font.weight: Font.Normal
    // faint dark halo keeps white text legible over bright parts of the
    // wallpaper showing through the smoked crystal glass
    style: Text.Outline
    styleColor: Qt.rgba(0, 0, 0, 0.35)
}
