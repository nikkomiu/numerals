package io.github.nikkomiu.numerals;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.database.Cursor;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;

/**
 * The app's activity. The editor runs in native code (libnumerals_android.so); this class only
 * does what needs Android's Java API: the share sheet for exported files, and the system file
 * picker for opening them.
 */
public class NumeralsActivity extends NativeActivity {
    private static final int PICK_REQUEST = 7001;

    /** Called from native code with the copied file's path, or null if nothing was picked. */
    private static native void onPicked(String path);

    /** Open the share sheet for a file under files/exports. Called from native code. */
    public void share(final String path, final String mime) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                File file = new File(path);
                Uri uri = ExportProvider.uriFor(NumeralsActivity.this, file);
                Intent send = new Intent(Intent.ACTION_SEND);
                send.setType(mime);
                send.putExtra(Intent.EXTRA_STREAM, uri);
                send.putExtra(Intent.EXTRA_SUBJECT, file.getName());
                send.setClipData(ClipData.newRawUri(file.getName(), uri));
                send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                startActivity(Intent.createChooser(send, "Send " + file.getName()));
            }
        });
    }

    /** Show the system file picker. The answer comes back to onPicked. */
    public void pick(final String mime) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                Intent open = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                open.addCategory(Intent.CATEGORY_OPENABLE);
                // Song files have no registered type, so ask for anything.
                open.setType("*/*");
                startActivityForResult(open, PICK_REQUEST);
            }
        });
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != PICK_REQUEST) {
            return;
        }
        String copied = null;
        if (resultCode == RESULT_OK && data != null && data.getData() != null) {
            copied = copyToCache(data.getData());
        }
        onPicked(copied);
    }

    /** Copy the picked document into the cache, where native code can read it as a file. */
    private String copyToCache(Uri uri) {
        String name = "picked";
        Cursor c = getContentResolver().query(uri, null, null, null, null);
        if (c != null) {
            try {
                int col = c.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (c.moveToFirst() && col >= 0) {
                    name = new File(c.getString(col)).getName();
                }
            } finally {
                c.close();
            }
        }
        File dir = new File(getCacheDir(), "picked");
        dir.mkdirs();
        File out = new File(dir, name);
        try (InputStream in = getContentResolver().openInputStream(uri);
                FileOutputStream os = new FileOutputStream(out)) {
            byte[] buf = new byte[16384];
            int n;
            while ((n = in.read(buf)) > 0) {
                os.write(buf, 0, n);
            }
            return out.getAbsolutePath();
        } catch (Exception e) {
            return null;
        }
    }
}
