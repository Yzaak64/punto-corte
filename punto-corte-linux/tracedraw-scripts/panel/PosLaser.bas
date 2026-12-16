Attribute VB_Name = "PosLaser"
' =====================================================================
' POS Láser · Panel para TraceDraw
' Abre el panel con Herramientas › Macros › PosLaser › PanelPOS (o con el
' atajo que le pongas en Opciones › Personalización › Comandos › Macros).
'
' Desde el panel: guardar tentativo, elegir placa, mandar acomodo, revisar
' y configurar qué color es cada operación. Los colores se guardan en
' TraceDraw (valen para todos los dibujos). Al mandar al POS cada figura
' lleva su operación escrita en el nombre (op-t-corte, op-r-taller…) y
' el POS solo lee ese nombre.
' =====================================================================
Option Explicit

Public Const BANDEJA_POR_DEFECTO As String = ""
Public Const APP As String = "POSLaser"
Public Const TOLERANCIA As Long = 6

Private mFiguras As Collection
Private mNombres As Collection
Private mOcultos As Collection

' Abre el panel. Es la macro a la que conviene ponerle atajo.
Public Sub PanelPOS()
    Dim f As Object
    On Error GoTo SinVentana
    Set f = frmPOS
    On Error GoTo NoAbre
    ' 0 = sin bloquear TraceDraw (se pueden seleccionar diseños con el panel abierto). No usar
    ' vbModeless: TraceDraw no conoce esa constante y entonces usa el ShowModal del formulario,
    ' que se pierde (queda en «bloquear») cada vez que TraceDraw guarda el proyecto de macros.
    f.Show 0
    Exit Sub
SinVentana:
    MsgBox "No encuentro la ventana del panel (frmPOS)." & vbCrLf & vbCrLf & _
        "Los dos archivos deben cargarse JUNTOS en el mismo proyecto (PosLaser.bas y frmPOS.frm a la vez, con Ctrl+clic)." & vbCrLf & vbCrLf & "Detalle: " & Err.Number & " " & Err.Description, vbExclamation, "POS Láser"
    Exit Sub
NoAbre:
    MsgBox "La ventana del panel no se pudo abrir." & vbCrLf & "Detalle: " & Err.Number & " " & Err.Description & vbCrLf & vbCrLf & _
        "Manda una captura de este mensaje.", vbExclamation, "POS Láser"
End Sub


' ---------------------------------------------------------------- operaciones
Public Function ClavesOperacion() As Variant
    ClavesOperacion = Array("corte", "grabado_relleno", "marcado", "grabado_foto", "medio_corte", "guia", "taller", "cliente", "zona_cortada", "material")
End Function

Public Function NombresOperacion() As Variant
    NombresOperacion = Array("Corte", "Grabado de relleno", "Marcado (línea)", "Grabado de foto", "Medio corte", "Guía (no va al láser)", "Se queda en el taller (pedacería)", "Se lo lleva el cliente (anula el taller)", "Zona ya cortada", "Material del negocio (placa y pedacería)")
End Function

Public Function NombreOperacion(ByVal clave As String) As String
    Dim c As Variant, n As Variant, i As Long
    c = ClavesOperacion()
    n = NombresOperacion()
    NombreOperacion = clave
    For i = 0 To UBound(c)
        If c(i) = clave Then NombreOperacion = n(i)
    Next i
End Function

' ---------------------------------------------------------------- colores
Private Function ColoresDeFabrica() As Object
    ' Sin colores de fábrica: cada color se asigna desde el panel.
    Set ColoresDeFabrica = CreateObject("Scripting.Dictionary")
End Function

' Colores de la paleta del documento (los que ves abajo en TraceDraw), sin repetir: Array de "#rrggbb".
Public Function ColoresDePaleta() As Variant
    Dim vistos As Object, i As Long, pal As Object, h As String
    Set vistos = CreateObject("Scripting.Dictionary")
    On Error Resume Next
    Set pal = ActiveDocument.Palette
    If Not pal Is Nothing Then
        For i = 1 To pal.ColorCount
            h = NormalizarHex(pal.Color(i).HexValue)
            If Not vistos.Exists(h) Then vistos(h) = True
        Next i
    End If
    If vistos.Count = 0 Then
        ColoresDePaleta = Array()
    Else
        ColoresDePaleta = vistos.Keys
    End If
End Function

' Tabla completa: la de fábrica con lo que configuraste encima.
Public Function TablaColores() As Object
    Dim d As Object, propios As Variant, i As Long
    Set d = ColoresDeFabrica()
    propios = GetAllSettings(APP, "Colores")
    If Not IsEmpty(propios) Then
        For i = LBound(propios, 1) To UBound(propios, 1)
            d(LCase(propios(i, 0))) = propios(i, 1)
        Next i
    End If
    Set TablaColores = d
End Function

' El color con el que se dibujan las placas y la pedacería ("" si no se ha asignado).
Public Function ColorMaterialTD() As String
    Dim tabla As Object, k As Variant
    ColorMaterialTD = ""
    Set tabla = TablaColores()
    For Each k In tabla.Keys
        If tabla(k) = "material" Then
            ColorMaterialTD = k
            Exit Function
        End If
    Next k
End Function

Public Sub GuardarColor(ByVal hex As String, ByVal operacion As String)
    SaveSetting APP, "Colores", NormalizarHex(hex), operacion
End Sub

Public Function ColoresDeFabricaOtraVez() As Boolean
    On Error Resume Next
    DeleteSetting APP, "Colores"
    ColoresDeFabricaOtraVez = True
End Function

Public Function NormalizarHex(ByVal h As String) As String
    h = LCase(Trim(h))
    If Left(h, 1) = "#" Then h = Mid(h, 2)
    NormalizarHex = "#" & Right("000000" & h, 6)
End Function

Private Function Canal(ByVal h As String, ByVal i As Long) As Long
    Canal = CLng("&H" & Mid(h, 2 + i * 2, 2))
End Function

' La operación de un color ("" si ninguna). Un color parecido (±TOLERANCIA por canal) cuenta igual.
Public Function OperacionDe(ByVal hex As String, ByVal tabla As Object) As String
    Dim k As Variant, d As Long, mejor As Long, i As Long, dd As Long
    OperacionDe = ""
    If hex = "" Then Exit Function
    hex = NormalizarHex(hex)
    If tabla.Exists(hex) Then
        If tabla(hex) <> "ninguna" Then OperacionDe = tabla(hex)
        Exit Function
    End If
    mejor = 999
    For Each k In tabla.Keys
        If tabla(k) <> "ninguna" Then
            d = 0
            For i = 0 To 2
                dd = Abs(Canal(k, i) - Canal(hex, i))
                If dd > d Then d = dd
            Next i
            If d <= TOLERANCIA And d < mejor Then
                mejor = d
                OperacionDe = tabla(k)
            End If
        End If
    Next k
End Function

Public Function ColorContorno(ByVal s As Object) As String
    ColorContorno = ""
    On Error Resume Next
    If s.Outline.Type = cdrNoOutline Then Exit Function
    If s.Outline.Width <= 0 Then Exit Function
    ColorContorno = NormalizarHex(s.Outline.Color.HexValue)
End Function

Public Function ColorRelleno(ByVal s As Object) As String
    ColorRelleno = ""
    On Error Resume Next
    If s.Fill.Type <> cdrUniformFill Then Exit Function
    ColorRelleno = NormalizarHex(s.Fill.UniformColor.HexValue)
End Function

Public Function EsDeLaPlantilla(ByVal s As Object) As Boolean
    Dim n As String
    n = s.Name
    EsDeLaPlantilla = (Left(n, 9) = "pos-placa" Or Left(n, 8) = "pos-zona" Or Left(n, 8) = "pos-nota" Or Left(n, 9) = "pos-fondo")
End Function

Public Function EsGrupo(ByVal s As Object) As Boolean
    EsGrupo = (s.Type = cdrGroupShape)
End Function

' ---------------------------------------------------------------- figuras
Public Function Seleccion() As Object
    Set Seleccion = ActiveSelectionRange
End Function

Public Function HaySeleccion() As Boolean
    HaySeleccion = (ActiveSelectionRange.Count > 0)
End Function

' Lo que se manda: la selección, o la página si no hay nada seleccionado.
Public Function FigurasDeTrabajo() As Object
    If HaySeleccion() Then
        Set FigurasDeTrabajo = ActiveSelectionRange
    Else
        Set FigurasDeTrabajo = ActivePage.Shapes
    End If
End Function

' Junta los colores sin operación, cuenta operaciones y textos.
Public Sub Revisar(ByVal figuras As Object, ByVal tabla As Object, ByVal sinOperacion As Object, ByVal cuenta As Object, ByRef textos As Long)
    Dim i As Long, s As Object, h As Variant, op As String
    For i = 1 To figuras.Count
        Set s = figuras.Item(i)
        If Not EsDeLaPlantilla(s) Then
            If EsGrupo(s) Then
                Revisar s.Shapes, tabla, sinOperacion, cuenta, textos
            ElseIf s.Type = cdrTextShape Then
                textos = textos + 1
            ElseIf s.Type <> cdrBitmapShape Then
                For Each h In Array(ColorContorno(s), ColorRelleno(s))
                    If h <> "" Then
                        op = OperacionDe(h, tabla)
                        If op = "" Then
                            sinOperacion(h) = True
                        Else
                            If cuenta.Exists(op) Then
                                cuenta(op) = cuenta(op) + 1
                            Else
                                cuenta(op) = 1
                            End If
                        End If
                    End If
                Next h
            End If
        End If
    Next i
End Sub

' Convierte a curvas los textos de las figuras (entrando en grupos; la plantilla no se toca).
' Devuelve cuántos convirtió; «fallas» cuenta los que TraceDraw no pudo convertir.
Public Function ConvertirTextos(ByVal figuras As Object, ByRef fallas As Long) As Long
    Dim i As Long, s As Object, n As Long
    n = 0
    For i = 1 To figuras.Count
        Set s = figuras.Item(i)
        If Not EsDeLaPlantilla(s) Then
            If EsGrupo(s) Then
                n = n + ConvertirTextos(s.Shapes, fallas)
            ElseIf s.Type = cdrTextShape Then
                If ConvertirUnTexto(s) Then n = n + 1 Else fallas = fallas + 1
            End If
        End If
    Next i
    ConvertirTextos = n
End Function

Private Function ConvertirUnTexto(ByVal s As Object) As Boolean
    On Error GoTo NoSePudo
    s.ConvertToCurves
    ConvertirUnTexto = True
    Exit Function
NoSePudo:
    ConvertirUnTexto = False
End Function

' Espera (sin pasar de «segundos») a que aparezca alguno de los dos archivos que contesta el POS.
' Mientras espera, TraceDraw no deja tocar el dibujo: por eso la espera es corta y, si el POS
' tarda más, el panel suelta TraceDraw y la respuesta se recoge con «Ver respuesta».
Public Function EsperarArchivos(ByVal a As String, ByVal b As String, ByVal segundos As Double) As Boolean
    Dim t0 As Double
    t0 = Timer
    Do
        If HayArchivo(a) Or HayArchivo(b) Then
            Esperar 0.3
            EsperarArchivos = True
            Exit Function
        End If
        If Timer - t0 > segundos Or Timer < t0 Then Exit Do
        Esperar 0.5
    Loop
    EsperarArchivos = False
End Function

Public Function HayArchivo(ByVal ruta As String) As Boolean
    HayArchivo = False
    If ruta = "" Then Exit Function
    On Error Resume Next
    HayArchivo = (Dir(ruta) <> "")
End Function

' Texto con los avisos ("" si todo bien).
Public Function Avisos(ByVal figuras As Object) As String
    Dim tabla As Object, sinOp As Object, cuenta As Object, textos As Long, t As String
    Set tabla = TablaColores()
    Set sinOp = CreateObject("Scripting.Dictionary")
    Set cuenta = CreateObject("Scripting.Dictionary")
    textos = 0
    Revisar figuras, tabla, sinOp, cuenta, textos
    t = ""
    If sinOp.Count > 0 Then t = t & "Colores sin operación: " & Join(sinOp.Keys, ", ") & " (asígnalos en la parte de Colores)" & vbCrLf
    If textos > 0 Then t = t & textos & " texto(s) sin convertir a curvas" & vbCrLf
    Avisos = t
End Function

Public Function Resumen(ByVal figuras As Object) As String
    Dim tabla As Object, sinOp As Object, cuenta As Object, textos As Long, k As Variant, t As String
    Set tabla = TablaColores()
    Set sinOp = CreateObject("Scripting.Dictionary")
    Set cuenta = CreateObject("Scripting.Dictionary")
    textos = 0
    Revisar figuras, tabla, sinOp, cuenta, textos
    t = ""
    For Each k In cuenta.Keys
        t = t & NombreOperacion(k) & ": " & cuenta(k) & vbCrLf
    Next k
    If t = "" Then t = "Ninguna operación reconocida." & vbCrLf
    If sinOp.Count > 0 Then t = t & "Sin operación: " & Join(sinOp.Keys, ", ") & vbCrLf
    If textos > 0 Then t = t & textos & " texto(s) sin convertir a curvas" & vbCrLf
    If sinOp.Count = 0 And textos = 0 Then t = t & "Todo tiene operación."
    Resumen = t
End Function

' Colores (sin repetir) de las figuras, entrando en grupos.
Public Sub JuntarColores(ByVal figuras As Object, ByVal vistos As Object)
    Dim i As Long, s As Object, h As Variant
    For i = 1 To figuras.Count
        Set s = figuras.Item(i)
        If EsDeLaPlantilla(s) Then
            ' la placa no es parte del diseño
        ElseIf EsGrupo(s) Then
            JuntarColores s.Shapes, vistos
        Else
            For Each h In Array(ColorContorno(s), ColorRelleno(s))
                If h <> "" Then vistos(h) = True
            Next h
        End If
    Next i
End Sub

' ---------------------------------------------------------------- exportar
' Pone la operación en el nombre de cada figura. Los grupos no guardan su
' nombre en el SVG, así que el prefijo (pos-sel) baja a cada figura de adentro.
Private Sub Etiquetar(ByVal figuras As Object, ByVal prefijo As String, ByVal tabla As Object, ByVal excluir As Object)
    Dim i As Long, s As Object, t As String, r As String, nombre As String
    For i = 1 To figuras.Count
        Set s = figuras.Item(i)
        If excluir Is Nothing Then
            Etiquetar1 s, prefijo, tabla
        ElseIf Not excluir.Exists(CStr(s.StaticID)) Then
            Etiquetar1 s, prefijo, tabla
        End If
    Next i
End Sub

Private Sub Etiquetar1(ByVal s As Object, ByVal prefijo As String, ByVal tabla As Object)
    Dim t As String, r As String, nombre As String
    If EsDeLaPlantilla(s) Then Exit Sub
    If EsGrupo(s) Then
        Etiquetar s.Shapes, prefijo, tabla, Nothing
        Exit Sub
    End If
    nombre = prefijo
    t = OperacionDe(ColorContorno(s), tabla)
    r = OperacionDe(ColorRelleno(s), tabla)
    ' El color del material es solo para placas: en un diseño no se manda.
    If t = "material" Then t = ""
    If r = "material" Then r = ""
    ' Lo que no tiene ninguna operación no se manda (se oculta mientras se exporta).
    If t = "" And r = "" And s.Type <> cdrBitmapShape And (ColorContorno(s) <> "" Or ColorRelleno(s) <> "") Then
        mOcultos.Add s
        s.Visible = False
        Exit Sub
    End If
    If t <> "" Then nombre = nombre & IIf(nombre = "", "", "__") & "op-t-" & t
    If r <> "" Then nombre = nombre & IIf(nombre = "", "", "__") & "op-r-" & r
    If nombre <> "" Then
        mFiguras.Add s
        mNombres.Add CStr(s.Name)
        s.Name = nombre
    End If
End Sub

' Exporta la página con las etiquetas y deja los nombres como estaban.
' Con soloSeleccion, lo seleccionado va marcado "pos-sel" y el POS se queda solo con eso.
Public Function ExportarEtiquetado(ByVal ruta As String, ByVal soloSeleccion As Boolean) As Long
    Dim marcados As Collection, i As Long
    Set marcados = New Collection
    If soloSeleccion And HaySeleccion() Then
        For i = 1 To ActiveSelectionRange.Count
            marcados.Add ActiveSelectionRange.Item(i)
        Next i
    End If
    ExportarMarcados ruta, marcados
    ExportarEtiquetado = marcados.Count
End Function

' Exporta la página: las figuras de «marcados» van como selección (pos-sel); si está vacía, toda la página.
Public Sub ExportarMarcados(ByVal ruta As String, ByVal marcados As Collection)
    Dim tabla As Object, elegidos As Object, i As Long, s As Object
    Set tabla = TablaColores()
    Set mFiguras = New Collection
    Set mNombres = New Collection
    Set mOcultos = New Collection
    Set elegidos = CreateObject("Scripting.Dictionary")
    On Error GoTo Fallo
    For i = 1 To marcados.Count
        Set s = marcados.Item(i)
        elegidos(CStr(s.StaticID)) = True
        ' Cada objeto marcado (grupo, figuras soldadas o pieza suelta) se acomoda como una sola unidad.
        Etiquetar1 s, "pos-sel__pos-grp-" & i, tabla
    Next i
    Etiquetar ActivePage.Shapes, "", tabla, elegidos
    ActiveDocument.Export ruta, cdrSVG
    RestaurarNombres
    Exit Sub
Fallo:
    Dim msg As String
    msg = Err.Description
    RestaurarNombres
    Err.Raise vbObjectError + 1, "POS", "No se pudo exportar: " & msg
End Sub

' «Elegir espacio»: exporta SOLO las piezas tomadas (nada más de la página: ni nombres, ni otros
' diseños, ni la plantilla). Los textos sin convertir no se mandan. Deja la selección como estaba.
Public Function ExportarSoloPiezas(ByVal ruta As String, ByVal piezas As Collection) As Long
    Dim tabla As Object, i As Long, s As Object, sr As Object, antes As Object, n As Long, msg As String
    Set tabla = TablaColores()
    Set mFiguras = New Collection
    Set mNombres = New Collection
    Set mOcultos = New Collection
    On Error GoTo Fallo
    Set antes = ActiveDocument.CreateShapeRange
    If HaySeleccion() Then
        For i = 1 To ActiveSelectionRange.Count
            antes.Add ActiveSelectionRange.Item(i)
        Next i
    End If
    Set sr = ActiveDocument.CreateShapeRange
    For i = 1 To piezas.Count
        Set s = piezas.Item(i)
        If Not EsDeLaPlantilla(s) And s.Type <> cdrTextShape Then
            ' Cada pieza (grupo, figuras soldadas o curva suelta) se acomoda como una sola unidad.
            Etiquetar1 s, "pos-sel__pos-grp-" & i, tabla
            sr.Add s
            n = n + 1
        End If
    Next i
    If n = 0 Then Err.Raise vbObjectError + 2, "POS", "Entre las piezas tomadas no hay ninguna figura para cortar (¿son textos?)."
    ActiveDocument.ClearSelection
    sr.CreateSelection
    ActiveDocument.Export ruta, cdrSVG, cdrSelection
    ActiveDocument.ClearSelection
    If antes.Count > 0 Then antes.CreateSelection
    RestaurarNombres
    ExportarSoloPiezas = n
    Exit Function
Fallo:
    msg = Err.Description
    On Error Resume Next
    ActiveDocument.ClearSelection
    If Not antes Is Nothing Then If antes.Count > 0 Then antes.CreateSelection
    RestaurarNombres
    On Error GoTo 0
    Err.Raise vbObjectError + 1, "POS", "No se pudo exportar: " & msg
End Function

Private Sub RestaurarNombres()
    Dim i As Long
    On Error Resume Next
    For i = mFiguras.Count To 1 Step -1
        mFiguras.Item(i).Name = mNombres.Item(i)
    Next i
    If Not mOcultos Is Nothing Then
        For i = 1 To mOcultos.Count
            mOcultos.Item(i).Visible = True
        Next i
    End If
    Set mFiguras = New Collection
    Set mNombres = New Collection
    Set mOcultos = New Collection
End Sub

' ---------------------------------------------------------------- plantilla
' Busca el contorno "pos-placa-<placa>__<folio>__m<material>"; devuelve Array(placa, folio, material) o Empty.
Public Function BuscarPlantilla(ByVal figuras As Object) As Variant
    Dim i As Long, s As Object, n As String, partes As Variant, dentro As Variant
    BuscarPlantilla = Empty
    For i = 1 To figuras.Count
        Set s = figuras.Item(i)
        n = s.Name
        If Left(n, 10) = "pos-placa-" Then
            partes = Split(Mid(n, 11), "__")
            If UBound(partes) >= 2 Then
                BuscarPlantilla = Array(partes(0), partes(1), Replace(partes(2), "m", "", 1, 1))
                Exit Function
            End If
        End If
        If EsGrupo(s) Then
            dentro = BuscarPlantilla(s.Shapes)
            If Not IsEmpty(dentro) Then
                BuscarPlantilla = dentro
                Exit Function
            End If
        End If
    Next i
End Function

' ---------------------------------------------------------------- utilidades
Public Function MarcaDeTiempo() As String
    MarcaDeTiempo = Format(Now, "yyyymmdd-hhnnss")
End Function

Public Function LimpiarParaNombre(ByVal t As String) As String
    Dim c As Variant
    t = Trim(t)
    For Each c In Array("\", "/", ":", "*", "?", """", "<", ">", "|")
        t = Replace(t, c, "")
    Next c
    Do While InStr(t, "  ") > 0
        t = Replace(t, "  ", " ")
    Loop
    LimpiarParaNombre = Replace(t, " ", "_")
End Function

Public Function Bandeja() As String
    Bandeja = GetSetting(APP, "General", "Bandeja", BANDEJA_POR_DEFECTO)
End Function

' ---------------------------------------------------------------- datos del POS
' El POS deja en <bandeja>/_pos/datos.txt los tickets abiertos, sus materiales y una placa entera
' libre por material. Las macros no usan la red: leen ese archivo.
Public Function LeerLineas(ByVal ruta As String) As Collection
    Dim c As New Collection, f As Integer, l As String
    Set LeerLineas = c
    If Dir(ruta) = "" Then Exit Function
    f = FreeFile
    Open ruta For Input As #f
    Do While Not EOF(f)
        Line Input #f, l
        If Trim(l) <> "" Then c.Add l
    Loop
    Close #f
End Function

Public Function RutaDatos() As String
    RutaDatos = Bandeja() & "/_pos/datos.txt"
End Function

Public Function CarpetaPlantillas() As String
    CarpetaPlantillas = Bandeja() & "/para-tracedraw"
End Function

' Pausa sin bloquear el conteo del tiempo (las macros no tienen Sleep).
Public Sub Esperar(ByVal segundos As Double)
    Dim t As Double
    t = Timer
    Do While Timer >= t And Timer < t + segundos
    Loop
End Sub

Public Sub BorrarSiExiste(ByVal ruta As String)
    On Error Resume Next
    If Dir(ruta) <> "" Then Kill ruta
End Sub

' ---------------------------------------------------------------- placa en el dibujo
' Dibuja una placa (fondo con el color del material + contorno gris con el nombre que entiende el POS).
Public Sub DibujarPlaca(ByVal placaId As String, ByVal folio As String, ByVal materialId As String, ByVal anchoMm As Double, ByVal altoMm As Double)
    Dim o As Object
    ActiveDocument.Unit = cdrMillimeter
    Set o = ActiveLayer.CreateRectangle(0, altoMm, anchoMm, 0)
    o.Name = "pos-placa-" & placaId & "__" & folio & "__m" & materialId
    PrepararPlaca o
End Sub

' La placa: solo relleno con el color del material, sin contorno, hasta abajo y bloqueada
' (así al mover el diseño no se selecciona la placa).
Public Sub PrepararPlaca(ByVal o As Object)
    On Error Resume Next
    o.Locked = False
    o.Fill.ApplyUniformFill CreateColor(ColorMaterialTD())
    o.Outline.SetNoOutline
    o.OrderToBack
    o.Locked = True
End Sub

' Después de traer una plantilla: deja sus partes sueltas (cada pieza sigue siendo su propio grupo),
' la placa hasta abajo con el color del material y las marcas bloqueadas.
' Con «Varias pedacerías» la plantilla trae varias placas: se hace con cada una.
Public Function AcomodarPlantillaTraida() As Boolean
    Dim pl As Object, i As Long, s As Object, vueltas As Long, padre As Object, placas As Collection, nombres As New Collection, k As Long
    Set placas = TodasLasPlacas(ActivePage.Shapes)
    If placas.Count = 0 Then Exit Function
    For k = 1 To placas.Count
        nombres.Add placas.Item(k).Name
    Next k
    On Error Resume Next
    For k = 1 To nombres.Count
        Set pl = PlacaPorNombre(ActivePage.Shapes, nombres.Item(k))
        For vueltas = 1 To 3
            If pl Is Nothing Then Exit For
            Set padre = Nothing
            Set padre = pl.ParentGroup
            If padre Is Nothing Then Exit For
            padre.Ungroup
            Set pl = PlacaPorNombre(ActivePage.Shapes, nombres.Item(k))
        Next vueltas
    Next k
    For i = ActivePage.Shapes.Count To 1 Step -1
        Set s = ActivePage.Shapes.Item(i)
        If Left(s.Name, 8) = "pos-zona" Or Left(s.Name, 8) = "pos-nota" Or Left(s.Name, 9) = "pos-fondo" Then
            s.OrderToBack
            s.Locked = True
        End If
    Next i
    For k = 1 To nombres.Count
        Set pl = PlacaPorNombre(ActivePage.Shapes, nombres.Item(k))
        If Not pl Is Nothing Then PrepararPlaca pl
    Next k
    AcomodarPlantillaTraida = True
End Function

' Todas las placas ("pos-placa-…") de la página, también las que están dentro de grupos.
Public Function TodasLasPlacas(ByVal figuras As Object) As Collection
    Dim c As New Collection
    JuntarPlacas figuras, c
    Set TodasLasPlacas = c
End Function

Private Sub JuntarPlacas(ByVal figuras As Object, ByVal c As Collection)
    Dim i As Long, s As Object
    For i = 1 To figuras.Count
        Set s = figuras.Item(i)
        If Left(s.Name, 10) = "pos-placa-" Then
            c.Add s
        ElseIf EsGrupo(s) Then
            JuntarPlacas s.Shapes, c
        End If
    Next i
End Sub

' La placa con ese nombre exacto; Nothing si no está.
Public Function PlacaPorNombre(ByVal figuras As Object, ByVal nombre As String) As Object
    Dim i As Long, s As Object, dentro As Object
    Set PlacaPorNombre = Nothing
    For i = 1 To figuras.Count
        Set s = figuras.Item(i)
        If s.Name = nombre Then
            Set PlacaPorNombre = s
            Exit Function
        End If
        If EsGrupo(s) Then
            Set dentro = PlacaPorNombre(s.Shapes, nombre)
            If Not dentro Is Nothing Then
                Set PlacaPorNombre = dentro
                Exit Function
            End If
        End If
    Next i
End Function

' Datos de una placa por su nombre "pos-placa-<placa>__<folio>__m<material>": Array(placa, folio, material) o Empty.
Public Function DatosDePlaca(ByVal s As Object) As Variant
    Dim partes As Variant
    DatosDePlaca = Empty
    If Left(s.Name, 10) <> "pos-placa-" Then Exit Function
    partes = Split(Mid(s.Name, 11), "__")
    If UBound(partes) >= 2 Then DatosDePlaca = Array(partes(0), partes(1), Replace(partes(2), "m", "", 1, 1))
End Function

' La placa (contorno "pos-placa-…") de la página; Nothing si no hay.
Public Function FiguraPlaca(ByVal figuras As Object) As Object
    Dim i As Long, s As Object, dentro As Object
    Set FiguraPlaca = Nothing
    For i = 1 To figuras.Count
        Set s = figuras.Item(i)
        If Left(s.Name, 10) = "pos-placa-" Then
            Set FiguraPlaca = s
            Exit Function
        End If
        If EsGrupo(s) Then
            Set dentro = FiguraPlaca(s.Shapes)
            If Not dentro Is Nothing Then
                Set FiguraPlaca = dentro
                Exit Function
            End If
        End If
    Next i
End Function

' Las figuras de arriba de la página cuyo centro cae sobre la placa (lo que se va a cortar ahí).
Public Function FigurasSobrePlaca(ByVal placa As Object) As Collection
    Dim c As New Collection, i As Long, s As Object, x0 As Double, x1 As Double, y0 As Double, y1 As Double, cx As Double, cy As Double
    ActiveDocument.Unit = cdrMillimeter
    x0 = placa.LeftX
    x1 = placa.RightX
    y0 = placa.BottomY
    y1 = placa.TopY
    For i = 1 To ActivePage.Shapes.Count
        Set s = ActivePage.Shapes.Item(i)
        cx = (s.LeftX + s.RightX) / 2
        cy = (s.BottomY + s.TopY) / 2
        If cx >= x0 And cx <= x1 And cy >= y0 And cy <= y1 Then c.Add s
    Next i
    Set FigurasSobrePlaca = c
End Function

' Lo que se manda como corte: solo lo seleccionado que está sobre la placa, más las partes
' de la plantilla (placa, zonas, nota) que el POS necesita para saber dónde va.
' fuera = cuántas figuras seleccionadas quedaron fuera de la placa.
Public Function SeleccionSobrePlaca(ByVal placa As Object, ByRef piezas As Long, ByRef fuera As Long) As Collection
    Dim c As New Collection, i As Long, s As Object, x0 As Double, x1 As Double, y0 As Double, y1 As Double, cx As Double, cy As Double
    ActiveDocument.Unit = cdrMillimeter
    x0 = placa.LeftX
    x1 = placa.RightX
    y0 = placa.BottomY
    y1 = placa.TopY
    piezas = 0
    fuera = 0
    For i = 1 To ActiveSelectionRange.Count
        Set s = ActiveSelectionRange.Item(i)
        If Not EsDeLaPlantilla(s) Then
            cx = (s.LeftX + s.RightX) / 2
            cy = (s.BottomY + s.TopY) / 2
            If cx >= x0 And cx <= x1 And cy >= y0 And cy <= y1 Then
                c.Add s
                piezas = piezas + 1
            Else
                fuera = fuera + 1
            End If
        End If
    Next i
    For i = 1 To ActivePage.Shapes.Count
        Set s = ActivePage.Shapes.Item(i)
        If EsDeLaPlantilla(s) Then c.Add s
    Next i
    Set SeleccionSobrePlaca = c
End Function

' Colores sin operación, cuántas figuras hay por operación y textos sin convertir.
Public Sub AnalizarColores(ByVal figuras As Object, ByVal sinOperacion As Object, ByVal cuenta As Object, ByRef textos As Long)
    textos = 0
    Revisar figuras, TablaColores(), sinOperacion, cuenta, textos
End Sub
