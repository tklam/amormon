// Loaded into KWin by amormon; reports window geometry (never titles or contents).
(function () {
    var SERVICE = "org.amormon.Amormon";
    var last = "";

    function shown(w) {
        if (!w || w.deleted || w.minimized || w.hidden || w.managed === false) return false;
        if (!(w.normalWindow || w.dialog || w.utility)) return false;
        var desk = workspace.currentDesktop;
        if (w.desktops) {
            if (w.desktops.length && w.desktops.indexOf(desk) < 0) return false;
        } else if (!w.onAllDesktops && w.desktop !== desk) {
            return false;
        }
        var acts = w.activities;
        return !(acts && acts.length && acts.indexOf(workspace.currentActivity) < 0);
    }

    function rect(r) {
        return [r.x, r.y, r.width, r.height].join(" ");
    }

    function report() {
        var out = [];
        var v = workspace.virtualScreenGeometry;
        out.push("V " + rect(v));
        var screens = workspace.screens || [];
        for (var i = 0; i < screens.length; i++) {
            var work = workspace.clientArea(KWin.MaximizeArea, screens[i], workspace.currentDesktop);
            out.push("S " + rect(screens[i].geometry) + " " + rect(work));
        }
        var active = workspace.activeWindow;
        var wins = workspace.stackingOrder || [];
        for (var j = 0; j < wins.length; j++) {
            var w = wins[j];
            if (shown(w)) {
                out.push("W " + w.internalId + " " + rect(w.frameGeometry) + " " +
                    (w === active ? 1 : 0) + " " + (w.fullScreen ? 1 : 0));
            }
        }
        var msg = out.join("\n");
        if (msg !== last) {
            last = msg;
            callDBus(SERVICE, "/", SERVICE, "Update", msg);
        }
    }

    function on(obj, signals) {
        signals.forEach(function (s) {
            if (obj[s] && obj[s].connect) obj[s].connect(report);
        });
    }

    function watch(w) {
        on(w, ["frameGeometryChanged", "minimizedChanged", "desktopsChanged",
            "activitiesChanged", "fullScreenChanged", "hiddenChanged",
            // Plasma 6 tells scripts about restacking only here, not on the workspace. It
            // matters: windowActivated can come before the window has been raised.
            "stackingOrderChanged"]);
    }

    (workspace.stackingOrder || []).forEach(watch);
    workspace.windowAdded.connect(watch);
    on(workspace, ["windowAdded", "windowRemoved", "windowActivated", "stackingOrderChanged",
        "currentDesktopChanged", "currentActivityChanged", "screensChanged",
        "virtualScreenGeometryChanged"]);
    report();
})();
