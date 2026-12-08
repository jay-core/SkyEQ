/// SkyEQ's watch for the system asking it to quit: ⌘Q and the Dock's Quit
/// on the Mac, logging out anywhere. Qt then closes every window; the window
/// lets that close through instead of hiding to the tray, which would cancel
/// the quit.
#pragma once

#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QObject>

#include <atomic>

namespace skyeq {

/// True once the app was asked to quit.
inline std::atomic<bool> quitEventSeenFlag{false};

/// Notes the app's quit event and lets every event through.
class QuitWatch : public QObject {
public:
    using QObject::QObject;

protected:
    bool eventFilter(QObject *watched, QEvent *event) override {
        if (event->type() == QEvent::Quit) {
            quitEventSeenFlag.store(true);
        }
        return QObject::eventFilter(watched, event);
    }
};

/// Starts watching; once the app exists.
inline void watchQuitEvent() {
    if (QCoreApplication *app = QCoreApplication::instance()) {
        app->installEventFilter(new QuitWatch(app));
    }
}

/// True once the app was asked to quit.
inline bool quitEventSeen() {
    return quitEventSeenFlag.load();
}

}
