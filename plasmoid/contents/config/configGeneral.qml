import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

Kirigami.FormLayout {
    id: page
    property alias cfg_goalDays: goalSpin.value

    Kirigami.FormData.label: i18n("Goal:")
    QQC2.SpinBox {
        id: goalSpin
        from: 1
        to: 365
        Kirigami.FormData.label: i18n("Days:")
        Kirigami.FormData.supportingText: i18n("Streak goal used by the Milestones ring, rungs and progress bar.")
    }
}
