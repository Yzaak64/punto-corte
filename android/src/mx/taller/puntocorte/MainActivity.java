package mx.taller.puntocorte;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ContentValues;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.graphics.Color;
import android.view.Gravity;
import android.widget.FrameLayout;
import android.widget.ProgressBar;
import android.widget.TextView;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintManager;
import android.text.InputType;
import android.util.Base64;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.JavascriptInterface;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.Toast;

import java.io.File;
import java.io.FileOutputStream;
import java.io.OutputStream;
import java.util.ArrayList;

/**
 * Punto de corte para Android: abre el POS que corre en la laptop (por Tailscale) en una vista web,
 * con subida de archivos, descargas a Descargas/PuntoCorte e impresión del ticket.
 */
public class MainActivity extends Activity {
    private static final String PREFS = "punto_corte";
    private static final String K_SERVIDOR = "servidor";
    private static final int REQ_ARCHIVO = 1;
    private static final int REQ_PERMISO = 2;

    private WebView web;
    private WebView webImpresion;
    private ValueCallback<Uri[]> subida;
    private String servidor;
    private LinearLayout cargando;
    private TextView textoCargando;
    private final Handler reloj = new Handler(Looper.getMainLooper());
    private final Runnable tiempoAgotado = new Runnable() {
        public void run() {
            web.stopLoading();
            mostrarError("El servidor no respondió en 20 segundos.");
        }
    };

    @Override
    protected void onCreate(Bundle estado) {
        super.onCreate(estado);
        web = new WebView(this);
        FrameLayout raiz = new FrameLayout(this);
        raiz.addView(web, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        cargando = new LinearLayout(this);
        cargando.setOrientation(LinearLayout.VERTICAL);
        cargando.setGravity(Gravity.CENTER);
        cargando.setBackgroundColor(Color.WHITE);
        cargando.addView(new ProgressBar(this));
        textoCargando = new TextView(this);
        textoCargando.setGravity(Gravity.CENTER);
        textoCargando.setTextColor(Color.DKGRAY);
        textoCargando.setPadding(40, 30, 40, 0);
        cargando.addView(textoCargando);
        raiz.addView(cargando, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        cargando.setVisibility(View.GONE);
        setContentView(raiz);
        configurar(web);
        servidor = getSharedPreferences(PREFS, MODE_PRIVATE).getString(K_SERVIDOR, null);
        if (estado != null) {
            web.restoreState(estado);
        } else if (servidor == null) {
            pedirServidor(true);
        } else {
            cargar();
        }
    }

    @Override
    protected void onSaveInstanceState(Bundle salida) {
        super.onSaveInstanceState(salida);
        web.saveState(salida);
    }

    private void configurar(WebView w) {
        WebSettings s = w.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setDatabaseEnabled(true);
        s.setAllowFileAccess(false);
        s.setMediaPlaybackRequiresUserGesture(true);
        s.setBuiltInZoomControls(true);
        s.setDisplayZoomControls(false);
        s.setUseWideViewPort(true);
        s.setLoadWithOverviewMode(true);
        s.setTextZoom(100);
        s.setJavaScriptCanOpenWindowsAutomatically(true);
        s.setSupportMultipleWindows(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE);
        CookieManager.getInstance().setAcceptCookie(true);
        w.addJavascriptInterface(new Puente(), "PuntoCorteAndroid");
        w.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView v, String url) {
                if (servidor != null && url.startsWith(servidor)) return false;
                if (url.startsWith("data:") || url.startsWith("blob:") || url.startsWith("about:")) return false;
                // Ligas de fuera (mapas, WhatsApp, etc.): se abren con su app.
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
                } catch (Exception e) {
                    Toast.makeText(MainActivity.this, "No hay app para abrir: " + url, Toast.LENGTH_LONG).show();
                }
                return true;
            }

            @Override
            public void onPageStarted(WebView v, String url, Bitmap icono) {
                super.onPageStarted(v, url, icono);
            }

            @Override
            public void onPageFinished(WebView v, String url) {
                super.onPageFinished(v, url);
                reloj.removeCallbacks(tiempoAgotado);
                cargando.setVisibility(View.GONE);
            }

            @Override
            public void onReceivedError(WebView v, int codigo, String descripcion, String url) {
                mostrarError(descripcion);
            }
        });
        w.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> cb, FileChooserParams p) {
                if (subida != null) subida.onReceiveValue(null);
                subida = cb;
                Intent i = new Intent(Intent.ACTION_GET_CONTENT);
                i.addCategory(Intent.CATEGORY_OPENABLE);
                ArrayList<String> mimes = new ArrayList<String>();
                boolean cualquiera = false;
                for (String a : p.getAcceptTypes()) {
                    for (String t : a.split(",")) {
                        t = t.trim();
                        if (t.isEmpty()) continue;
                        if (t.startsWith(".")) cualquiera = true; // extensiones como .svg: Android no siempre las reconoce
                        else mimes.add(t);
                    }
                }
                if (cualquiera || mimes.isEmpty()) {
                    i.setType("*/*");
                } else if (mimes.size() == 1) {
                    i.setType(mimes.get(0));
                } else {
                    i.setType("*/*");
                    i.putExtra(Intent.EXTRA_MIME_TYPES, mimes.toArray(new String[0]));
                }
                if (p.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE) i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                try {
                    startActivityForResult(Intent.createChooser(i, "Elegir archivo"), REQ_ARCHIVO);
                } catch (Exception e) {
                    subida = null;
                    return false;
                }
                return true;
            }
        });
    }

    @Override
    protected void onActivityResult(int req, int res, Intent datos) {
        if (req != REQ_ARCHIVO || subida == null) {
            super.onActivityResult(req, res, datos);
            return;
        }
        Uri[] uris = null;
        if (res == RESULT_OK && datos != null) {
            ClipData clip = datos.getClipData();
            if (clip != null) {
                uris = new Uri[clip.getItemCount()];
                for (int k = 0; k < clip.getItemCount(); k++) uris[k] = clip.getItemAt(k).getUri();
            } else if (datos.getData() != null) {
                uris = new Uri[]{datos.getData()};
            }
        }
        subida.onReceiveValue(uris);
        subida = null;
    }

    private void cargar() {
        textoCargando.setText("Conectando con el POS…\n" + servidor + "\n\nSi tarda, revisa que Tailscale esté encendido aquí y en la laptop.");
        cargando.setVisibility(View.VISIBLE);
        reloj.removeCallbacks(tiempoAgotado);
        reloj.postDelayed(tiempoAgotado, 20000);
        web.loadUrl(servidor + "/app/");
    }

    private void mostrarError(String descripcion) {
        reloj.removeCallbacks(tiempoAgotado);
        cargando.setVisibility(View.GONE);
        String html = "<html><head><meta name='viewport' content='width=device-width, initial-scale=1'>"
                + "<style>body{font-family:sans-serif;padding:24px;color:#222}button{display:block;width:100%;padding:14px;margin:10px 0;font-size:16px;border:0;border-radius:8px;background:#1c2028;color:#fff}"
                + "button.b{background:#e4e6ea;color:#222}code{background:#f0f0f0;padding:2px 4px}</style></head><body>"
                + "<h2>No se pudo conectar al POS</h2>"
                + "<p>Servidor: <code>" + escapar(servidor) + "</code></p>"
                + "<p>Revisa que:<br>• La laptop esté prendida con el POS encendido.<br>• Tailscale esté <b>activo</b> en este teléfono (el interruptor de la app de Tailscale) y en la laptop.<br>• En la app de Tailscale, la laptop no diga «Offline».</p>"
                + "<p style='color:#888;font-size:13px'>" + escapar(descripcion) + "</p>"
                + "<button onclick='PuntoCorteAndroid.reintentar()'>Reintentar</button>"
                + "<button class='b' onclick='PuntoCorteAndroid.cambiarServidor()'>Cambiar servidor</button>"
                + "</body></html>";
        web.loadDataWithBaseURL(null, html, "text/html", "UTF-8", null);
    }

    private static String escapar(String t) {
        if (t == null) return "";
        return t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
    }

    private void pedirServidor(final boolean primeraVez) {
        final EditText campo = new EditText(this);
        campo.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        campo.setText(servidor != null ? servidor : "http://");
        campo.setHint("http://100.x.x.x:3000");
        campo.setSelection(campo.getText().length());
        LinearLayout caja = new LinearLayout(this);
        int m = (int) (20 * getResources().getDisplayMetrics().density);
        caja.setPadding(m, m / 2, m, 0);
        caja.addView(campo, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        AlertDialog.Builder b = new AlertDialog.Builder(this)
                .setTitle("Dirección del POS")
                .setMessage("Tailscale debe estar activo en este teléfono.\n\nLa dirección la ves en la computadora del POS: Configuración › Celular (algo como http://100.x.x.x:3000).")
                .setView(caja)
                .setCancelable(!primeraVez)
                .setPositiveButton("Conectar", new DialogInterface.OnClickListener() {
                    public void onClick(DialogInterface d, int w) {
                        String escrito = campo.getText().toString().trim();
                        if (escrito.isEmpty() || escrito.equals("http://") || escrito.equals("https://")) {
                            Toast.makeText(MainActivity.this, "Escribe la dirección del POS", Toast.LENGTH_LONG).show();
                            pedirServidor(primeraVez);
                            return;
                        }
                        servidor = normalizar(escrito);
                        getSharedPreferences(PREFS, MODE_PRIVATE).edit().putString(K_SERVIDOR, servidor).apply();
                        web.clearHistory();
                        cargar();
                    }
                });
        if (primeraVez) {
            b.setNegativeButton("Salir", new DialogInterface.OnClickListener() {
                public void onClick(DialogInterface d, int w) {
                    finish();
                }
            });
        } else {
            b.setNegativeButton("Cancelar", null);
        }
        b.show();
    }

    private static String normalizar(String t) {
        t = t.trim();
        if (!t.startsWith("http://") && !t.startsWith("https://")) t = "http://" + t;
        while (t.endsWith("/")) t = t.substring(0, t.length() - 1);
        if (t.endsWith("/app")) t = t.substring(0, t.length() - 4);
        if (t.endsWith("/api")) t = t.substring(0, t.length() - 4);
        // Sin puerto: el del POS.
        String sinEsquema = t.substring(t.indexOf("://") + 3);
        if (!sinEsquema.contains(":")) t = t + ":3000";
        return t;
    }

    @Override
    public void onBackPressed() {
        if (web.canGoBack()) {
            web.goBack();
            return;
        }
        new AlertDialog.Builder(this)
                .setTitle("Punto de corte")
                .setItems(new CharSequence[]{"Recargar", "Cambiar servidor", "Salir"}, new DialogInterface.OnClickListener() {
                    public void onClick(DialogInterface d, int w) {
                        if (w == 0) cargar();
                        else if (w == 1) pedirServidor(false);
                        else finish();
                    }
                })
                .show();
    }

    // ------------------------------------------------------------ archivos

    private String guardar(String nombre, byte[] datos, String mime) throws Exception {
        nombre = nombre.replaceAll("[\\\\/:*?\"<>|]", "_");
        if (Build.VERSION.SDK_INT >= 29) {
            ContentValues v = new ContentValues();
            v.put("_display_name", nombre);
            v.put("mime_type", mime);
            v.put("relative_path", Environment.DIRECTORY_DOWNLOADS + "/PuntoCorte");
            Uri uri = getContentResolver().insert(Uri.parse("content://media/external/downloads"), v);
            if (uri == null) throw new Exception("Android no dejó crear el archivo");
            OutputStream o = getContentResolver().openOutputStream(uri);
            try {
                o.write(datos);
            } finally {
                o.close();
            }
            return "Descargas/PuntoCorte/" + nombre;
        }
        File carpeta;
        if (checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED) {
            carpeta = new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "PuntoCorte");
        } else {
            requestPermissions(new String[]{Manifest.permission.WRITE_EXTERNAL_STORAGE}, REQ_PERMISO);
            carpeta = new File(getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS), "PuntoCorte");
        }
        carpeta.mkdirs();
        File f = new File(carpeta, nombre);
        FileOutputStream o = new FileOutputStream(f);
        try {
            o.write(datos);
        } finally {
            o.close();
        }
        return f.getAbsolutePath();
    }

    private void imprimir(String html, final String titulo, final double anchoMm, final double altoMm) {
        webImpresion = new WebView(this);
        webImpresion.getSettings().setJavaScriptEnabled(false);
        webImpresion.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(final WebView v, String url) {
                v.postDelayed(new Runnable() {
                    public void run() {
                        PrintManager pm = (PrintManager) getSystemService(PRINT_SERVICE);
                        PrintDocumentAdapter adaptador = v.createPrintDocumentAdapter(titulo);
                        int ancho = (int) Math.round(anchoMm / 25.4 * 1000);
                        int alto = (int) Math.round(altoMm / 25.4 * 1000);
                        PrintAttributes atributos = new PrintAttributes.Builder()
                                .setMediaSize(new PrintAttributes.MediaSize("ticket_pos", "Ticket " + Math.round(anchoMm) + "×" + Math.round(altoMm) + " mm", ancho, alto))
                                .setMinMargins(PrintAttributes.Margins.NO_MARGINS)
                                .build();
                        pm.print(titulo, adaptador, atributos);
                    }
                }, 400);
            }
        });
        webImpresion.loadDataWithBaseURL(servidor + "/app/", html, "text/html", "UTF-8", null);
    }

    /** Lo que la página puede pedirle al teléfono (window.PuntoCorteAndroid). */
    private class Puente {
        @JavascriptInterface
        public String guardarArchivo(String nombre, String base64, String mime) {
            try {
                final String ruta = guardar(nombre, Base64.decode(base64, Base64.DEFAULT), mime == null || mime.isEmpty() ? "application/octet-stream" : mime);
                runOnUiThread(new Runnable() {
                    public void run() {
                        Toast.makeText(MainActivity.this, "Guardado en " + ruta, Toast.LENGTH_LONG).show();
                    }
                });
                return ruta;
            } catch (final Exception e) {
                runOnUiThread(new Runnable() {
                    public void run() {
                        Toast.makeText(MainActivity.this, "No se pudo guardar: " + e.getMessage(), Toast.LENGTH_LONG).show();
                    }
                });
                return "";
            }
        }

        @JavascriptInterface
        public void imprimir(final String html, final String titulo, final double anchoMm, final double altoMm) {
            runOnUiThread(new Runnable() {
                public void run() {
                    MainActivity.this.imprimir(html, titulo, anchoMm, altoMm);
                }
            });
        }

        @JavascriptInterface
        public void reintentar() {
            runOnUiThread(new Runnable() {
                public void run() {
                    cargar();
                }
            });
        }

        @JavascriptInterface
        public void cambiarServidor() {
            runOnUiThread(new Runnable() {
                public void run() {
                    pedirServidor(false);
                }
            });
        }

        @JavascriptInterface
        public String servidor() {
            return servidor == null ? "" : servidor;
        }
    }

    @Override
    protected void onDestroy() {
        if (web != null) {
            ((ViewGroup) web.getParent()).removeView(web);
            web.destroy();
        }
        super.onDestroy();
    }
}
