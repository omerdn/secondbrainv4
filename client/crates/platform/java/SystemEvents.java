package dev.routune.client;

import android.app.Activity;
import android.app.Application;
import android.content.Context;
import android.net.ConnectivityManager;
import android.net.Network;
import android.os.Bundle;

/**
 * Passes reports of the system on to src/system/android.rs. Java, because Android calls a subclass
 * of NetworkCallback. build.rs compiles it into the library; the package has no classes of its own.
 */
final class SystemEvents extends ConnectivityManager.NetworkCallback
        implements Application.ActivityLifecycleCallbacks {
    private static native void network(boolean available);

    private static native void resumed();

    static void start(Application application) {
        Share.context = application;
        SystemEvents events = new SystemEvents();
        application.registerActivityLifecycleCallbacks(events);
        ConnectivityManager manager =
                (ConnectivityManager) application.getSystemService(Context.CONNECTIVITY_SERVICE);
        // The callback says nothing at first if there is no network.
        if (manager.getActiveNetwork() == null) {
            network(false);
        }
        manager.registerDefaultNetworkCallback(events);
    }

    /** There is a network, or the phone now uses another one. */
    @Override
    public void onAvailable(Network network) {
        network(true);
    }

    @Override
    public void onLost(Network network) {
        network(false);
    }

    /** In front again; perhaps also told once at the start, which does no harm. */
    @Override
    public void onActivityStarted(Activity activity) {
        resumed();
    }

    @Override
    public void onActivityCreated(Activity activity, Bundle state) {}

    @Override
    public void onActivityResumed(Activity activity) {}

    @Override
    public void onActivityPaused(Activity activity) {}

    @Override
    public void onActivityStopped(Activity activity) {}

    @Override
    public void onActivitySaveInstanceState(Activity activity, Bundle state) {}

    @Override
    public void onActivityDestroyed(Activity activity) {}
}
