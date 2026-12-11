#!/usr/bin/env python3
"""Prueba de Nestbolt sin el POS: acomoda copias de un diseño en una placa y abre el resultado.

Uso: prueba-nestbolt.py ARCHIVO.svg [cantidad] [ancho_mm] [alto_mm] [segundos] [giro] [separacion_mm]
  giro: grados por paso (90, 45, 15...), "libre" o lista "0,180".
"""
import json, os, re, subprocess, sys, time, webbrowser

aqui = os.path.dirname(os.path.abspath(__file__))
nestbolt = os.path.join(aqui, "..", "nestbolt", "bin", "nestbolt")
a = sys.argv[1:]
if not a:
    print(__doc__); sys.exit(1)
svg = os.path.abspath(a[0])
cantidad = int(a[1]) if len(a) > 1 else 60
ancho = float(a[2]) if len(a) > 2 else 1200
alto = float(a[3]) if len(a) > 3 else 2400
segundos = float(a[4]) if len(a) > 4 else 30
giro = a[5] if len(a) > 5 else "15"
separacion = float(a[6]) if len(a) > 6 else 2

def rotaciones(t):
    t = t.strip().lower()
    if t in ("libre", "free"):
        return {"kind": "free"}
    if "," in t:
        return {"kind": "list", "degrees": [float(x) for x in t.split(",") if x.strip()]}
    return {"kind": "step", "degrees": float(t)}

texto = open(svg, encoding="utf-8").read()
colores = sorted(set(c.lower() for c in re.findall(r'stroke="(#[0-9a-fA-F]{6})"', texto)))
if not colores:
    print("El SVG no tiene contornos con color (stroke=\"#rrggbb\")."); sys.exit(1)

nombre = os.path.splitext(os.path.basename(svg))[0]
salida = os.path.expanduser(f"~/Descargas/prueba-nestbolt/{nombre}-{time.strftime('%Y%m%d-%H%M%S')}")
os.makedirs(salida, exist_ok=True)
r = subprocess.run([nestbolt, "import", svg, "--output", "library.json", "--colors", ",".join(colores)], cwd=salida, capture_output=True, text=True)
if r.returncode != 0:
    print("Nestbolt no pudo leer el diseño:\n" + (r.stderr or r.stdout)[-800:]); sys.exit(1)
partes = json.load(open(os.path.join(salida, "library.json")))["parts"]
if not partes:
    print("Nestbolt no encontró piezas cerradas en el diseño."); sys.exit(1)
pedido = {
    "parts": [{"id": p["id"], "quantity": cantidad, "rotations": rotaciones(giro)} for p in partes],
    "sheets": [{"id": "placa", "width_mm": ancho, "height_mm": alto, "count": 1, "outline_mm": [], "defects_mm": []}],
    "spacing_mm": separacion, "edge_spacing_mm": 1, "mode": "fill_area",
}
json.dump(pedido, open(os.path.join(salida, "pedido.json"), "w"), indent=1)
print(f"Acomodando hasta {cantidad} de cada pieza ({len(partes)} pieza(s)) en {ancho:g}×{alto:g} mm, giro {giro}, separación {separacion:g} mm, {segundos:g} s…")
t0 = time.time()
r = subprocess.run([nestbolt, "nest", "--library", "library.json", "--request", "pedido.json", "--out-dir", "resultado",
                    "--seconds", str(segundos), "--seed", "1", "--sheet-outline", "true"], cwd=salida, capture_output=True, text=True)
rep = os.path.join(salida, "resultado", "report.json")
if not os.path.exists(rep):
    print("Nestbolt no dio resultado:\n" + (r.stderr or r.stdout)[-800:]); sys.exit(1)
m = json.load(open(rep))["validation"]["metrics"]
hoja = os.path.join(salida, "resultado", "sheet-0.svg")
vista = os.path.join(salida, "vista.svg")
v = open(hoja, encoding="utf-8").read()
v = re.sub(r'stroke-width="[0-9.]+"', 'stroke-width="2"', v)
v = v.replace('data-contour="outer" fill="none"', 'data-contour="outer" fill="#e8c9a0"')
open(vista, "w", encoding="utf-8").write(v)
print(f"\n  Piezas acomodadas: {m['placed_parts']} de {m['requested_parts']} pedidas")
print(f"  Aprovechamiento:   {m['utilization'] * 100:.1f} % de la placa")
print(f"  Tiempo:            {time.time() - t0:.0f} s")
print(f"\n  Vista:             {vista}")
print(f"  Para el láser:     {hoja}  (y sheet-0.dxf)")
try:
    subprocess.Popen(["xdg-open", vista], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
except Exception:
    pass
