package dev.routune.client;

import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.provider.MediaStore;
import java.io.OutputStream;

/**
 * Puts an image made on the device into Pictures/Routune and opens the share screen (OZ2, OZ6),
 * for src/share/android.rs. From Android 10 on this needs no permission; before it, it would need
 * storage access, which the app does not ask for.
 */
final class Share {
    static final int DONE = 0;
    static final int UNSUPPORTED = 1;
    static final int FAILED = 2;

    /** The application, set by SystemEvents.start. */
    static Context context;

    static int share(byte[] png, String name) {
        if (Build.VERSION.SDK_INT < 29) {
            return UNSUPPORTED;
        }
        Context context = Share.context;
        if (context == null) {
            return FAILED;
        }
        try {
            ContentResolver resolver = context.getContentResolver();
            ContentValues values = new ContentValues();
            values.put(MediaStore.MediaColumns.DISPLAY_NAME, name + ".png");
            values.put(MediaStore.MediaColumns.MIME_TYPE, "image/png");
            values.put(MediaStore.MediaColumns.RELATIVE_PATH, "Pictures/Routune");
            values.put(MediaStore.MediaColumns.IS_PENDING, 1);
            Uri uri =
                    resolver.insert(
                            MediaStore.Images.Media.getContentUri(
                                    MediaStore.VOLUME_EXTERNAL_PRIMARY),
                            values);
            if (uri == null) {
                return FAILED;
            }
            try (OutputStream out = resolver.openOutputStream(uri)) {
                out.write(png);
            }
            values.clear();
            values.put(MediaStore.MediaColumns.IS_PENDING, 0);
            resolver.update(uri, values, null, null);

            Intent send =
                    new Intent(Intent.ACTION_SEND)
                            .setType("image/png")
                            .putExtra(Intent.EXTRA_STREAM, uri)
                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            Intent chooser =
                    Intent.createChooser(send, null)
                            .addFlags(
                                    Intent.FLAG_ACTIVITY_NEW_TASK
                                            | Intent.FLAG_GRANT_READ_URI_PERMISSION);
            context.startActivity(chooser);
            return DONE;
        } catch (Exception e) {
            return FAILED;
        }
    }
}
