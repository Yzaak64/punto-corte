VERSION 5.00
Begin VB.Form frmPOS 
   Caption         =   "POS Láser"
   ClientHeight    =   8650
   ClientWidth     =   7200
   ShowModal       =   0   'False
   Begin VB.Label lblTitulo 
      Caption         =   "POS Láser"
      Height          =   300
      Left            =   120
      Top             =   90
      Width           =   6960
   End
   Begin VB.Label lblInicio 
      Caption         =   "¿Qué vas a hacer?"
      Height          =   255
      Left            =   240
      Top             =   660
      Width           =   6700
   End
   Begin VB.CommandButton cmdIrColores 
      Caption         =   "Asignar colores"
      ToolTipText     =   "Qué color es corte, grabado, pedacería…"
      Height          =   600
      Left            =   240
      Top             =   1060
      Width           =   6700
   End
   Begin VB.CommandButton cmdIrTentativo 
      Caption         =   "Tentativo"
      ToolTipText     =   "Guardar el diseño del ticket (CDR) y mandarlo al POS"
      Height          =   600
      Left            =   240
      Top             =   1810
      Width           =   6700
   End
   Begin VB.CommandButton cmdIrCorte 
      Caption         =   "Corte"
      ToolTipText     =   "Elegir material y espacio, acomodar y mandar el corte"
      Height          =   600
      Left            =   240
      Top             =   2560
      Width           =   6700
   End
   Begin VB.CommandButton cmdIrMateriales 
      Caption         =   "Configuración de materiales"
      ToolTipText     =   "Margen al borde, separación entre piezas y giro, por material y proveedor"
      Height          =   600
      Left            =   240
      Top             =   3310
      Width           =   6700
   End
   Begin VB.Label lblBandeja 
      Caption         =   "Carpeta bandeja del POS"
      Height          =   255
      Left            =   240
      Top             =   4260
      Width           =   6700
   End
   Begin VB.TextBox txtBandeja 
      Text            =   ""
      Height          =   315
      Left            =   240
      Top             =   4560
      Width           =   6000
   End
   Begin VB.CommandButton cmdBandeja 
      Caption         =   "..."
      ToolTipText     =   "Elegir la carpeta bandeja del POS"
      Height          =   315
      Left            =   6320
      Top             =   4560
      Width           =   620
   End
   Begin VB.CommandButton cmdSalir0 
      Caption         =   "Salir"
      Height          =   420
      Left            =   240
      Top             =   6160
      Width           =   6700
   End
   Begin VB.ListBox lstColores 
      Height          =   2600
      Left            =   240
      Top             =   660
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.Label lblColor 
      Caption         =   "Color"
      Height          =   255
      Left            =   240
      Top             =   3440
      Width           =   1000
      Visible         =   0   'False
   End
   Begin VB.ComboBox cboColor 
      Text            =   ""
      ToolTipText     =   "Paleta del documento. Si hay algo seleccionado en el dibujo, se usan sus colores."
      Height          =   315
      Left            =   1320
      Top             =   3410
      Width           =   5600
      Visible         =   0   'False
   End
   Begin VB.Label lblOperacion 
      Caption         =   "Operación"
      Height          =   255
      Left            =   240
      Top             =   3890
      Width           =   1000
      Visible         =   0   'False
   End
   Begin VB.ComboBox cboOperacion 
      Text            =   ""
      Height          =   315
      Left            =   1320
      Top             =   3860
      Width           =   5600
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdAsignar 
      Caption         =   "Asignar"
      ToolTipText     =   "A los colores de lo seleccionado; si no hay selección, al color elegido arriba"
      Height          =   420
      Left            =   240
      Top             =   4360
      Width           =   2150
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdQuitar 
      Caption         =   "Quitar color"
      ToolTipText     =   "El color marcado en la lista deja de tener operación"
      Height          =   420
      Left            =   2515
      Top             =   4360
      Width           =   2150
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdFabrica 
      Caption         =   "De fábrica"
      ToolTipText     =   "Deja la tabla vacía, para asignar uno por uno"
      Height          =   420
      Left            =   4790
      Top             =   4360
      Width           =   2150
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdRevisar 
      Caption         =   "Revisar colores"
      Height          =   420
      Left            =   240
      Top             =   6160
      Width           =   2150
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdRegresar1 
      Caption         =   "Regresar"
      Height          =   420
      Left            =   2515
      Top             =   6160
      Width           =   2150
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdSalir1 
      Caption         =   "Salir"
      Height          =   420
      Left            =   4790
      Top             =   6160
      Width           =   2150
      Visible         =   0   'False
   End
   Begin VB.Label lblFolioT 
      Caption         =   "Folio (escribe para buscar)"
      Height          =   255
      Left            =   240
      Top             =   660
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.ComboBox cboFolioT 
      Text            =   ""
      Height          =   315
      Left            =   240
      Top             =   960
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.Label lblInfoT 
      Caption         =   ""
      Height          =   600
      Left            =   240
      Top             =   1360
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdGuardarT 
      Caption         =   "Guardar tentativo"
      ToolTipText     =   "Guarda el CDR en el folio y lo sube al POS (también el SVG para medir)"
      Height          =   600
      Left            =   240
      Top             =   2160
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.Label lblNotaT 
      Caption         =   "Se manda lo seleccionado; si no hay nada seleccionado, toda la página."
      Height          =   500
      Left            =   240
      Top             =   2910
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdRegresar2 
      Caption         =   "Regresar"
      Height          =   420
      Left            =   240
      Top             =   6160
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdSalir2 
      Caption         =   "Salir"
      Height          =   420
      Left            =   3650
      Top             =   6160
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.Label lblFolioC 
      Caption         =   "Folio (escribe para buscar)"
      Height          =   255
      Left            =   240
      Top             =   660
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.ComboBox cboFolioC 
      Text            =   ""
      Height          =   315
      Left            =   240
      Top             =   960
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.Label lblMaterialC 
      Caption         =   "Material (los del ticket)"
      Height          =   255
      Left            =   240
      Top             =   1360
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.ComboBox cboMaterialC 
      Text            =   ""
      Height          =   315
      Left            =   240
      Top             =   1660
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdNuevo 
      Caption         =   "Nuevo (placa completa)"
      ToolTipText     =   "Dibuja la placa entera del material con su color"
      Height          =   420
      Left            =   240
      Top             =   2160
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdElegirEspacio 
      Caption         =   "Elegir espacio"
      ToolTipText     =   "Con las piezas seleccionadas: el POS busca los 3 mejores espacios (primero pedacería)"
      Height          =   420
      Left            =   3650
      Top             =   2160
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdVarias 
      Caption         =   "Varias pedacerías"
      ToolTipText     =   "Reparte lo seleccionado en varias pedacerías, primero las más chicas"
      Height          =   420
      Left            =   240
      Top             =   2710
      Width           =   4300
      Visible         =   0   'False
   End
   Begin VB.Label lblMaxPlacas 
      Caption         =   "Máx. pedacerías"
      Height          =   300
      Left            =   4670
      Top             =   2780
      Width           =   1350
      Visible         =   0   'False
   End
   Begin VB.TextBox txtMaxPlacas 
      Text            =   "10"
      Height          =   315
      Left            =   6070
      Top             =   2710
      Width           =   870
      Visible         =   0   'False
   End
   Begin VB.ListBox lstOpciones 
      Height          =   1000
      Left            =   240
      Top             =   3480
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdUsarOpcion 
      Caption         =   "Usar este espacio"
      ToolTipText     =   "Pone en el dibujo la placa elegida con las piezas acomodadas"
      Height          =   450
      Left            =   240
      Top             =   4580
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdAcomodo 
      Caption         =   "Mandar acomodo al POS"
      ToolTipText     =   "Manda lo que está sobre la placa; el POS revisa y lo aparta"
      Height          =   450
      Left            =   3650
      Top             =   4580
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdVerRespuesta 
      Caption         =   "Ver respuesta del POS"
      ToolTipText     =   "Si el POS tardó, aquí se recoge su respuesta (sin bloquear TraceDraw mientras tanto)"
      Height          =   420
      Left            =   240
      Top             =   5160
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdRegresar3 
      Caption         =   "Regresar"
      Height          =   420
      Left            =   240
      Top             =   6160
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdSalir3 
      Caption         =   "Salir"
      Height          =   420
      Left            =   3650
      Top             =   6160
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.Label lblFaltantes 
      Caption         =   "Estos colores no tienen operación. Elige uno de la tabla, su operación y Asignar. Lo que quede sin asignar no se manda."
      Height          =   500
      Left            =   240
      Top             =   660
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.ListBox lstFaltantes 
      Height          =   2400
      Left            =   240
      Top             =   1210
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.Label lblOpFaltante 
      Caption         =   "Operación"
      Height          =   255
      Left            =   240
      Top             =   3740
      Width           =   1000
      Visible         =   0   'False
   End
   Begin VB.ComboBox cboOpFaltante 
      Text            =   ""
      Height          =   315
      Left            =   1320
      Top             =   3710
      Width           =   5600
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdAsignarFaltante 
      Caption         =   "Asignar al color marcado"
      Height          =   420
      Left            =   240
      Top             =   4160
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdMandarFaltantes 
      Caption         =   "Listo, mandar"
      ToolTipText     =   "Manda con lo asignado; lo que siga sin operación no se manda"
      Height          =   420
      Left            =   240
      Top             =   6160
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdCancelarFaltantes 
      Caption         =   "Cancelar"
      Height          =   420
      Left            =   3650
      Top             =   6160
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.Label lblMaterialM 
      Caption         =   "Material (escribe para buscar)"
      Height          =   255
      Left            =   240
      Top             =   660
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.ComboBox cboMaterialM 
      Text            =   ""
      Height          =   315
      Left            =   240
      Top             =   960
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.Label lblMargenM 
      Caption         =   "Margen al borde del material (mm)"
      Height          =   255
      Left            =   240
      Top             =   1540
      Width           =   3600
      Visible         =   0   'False
   End
   Begin VB.TextBox txtMargenM 
      Text            =   ""
      Height          =   315
      Left            =   3920
      Top             =   1510
      Width           =   1500
      Visible         =   0   'False
   End
   Begin VB.Label lblSeparacionM 
      Caption         =   "Separación entre piezas (mm)"
      Height          =   255
      Left            =   240
      Top             =   2040
      Width           =   3600
      Visible         =   0   'False
   End
   Begin VB.TextBox txtSeparacionM 
      Text            =   ""
      Height          =   315
      Left            =   3920
      Top             =   2010
      Width           =   1500
      Visible         =   0   'False
   End
   Begin VB.Label lblSegundosM 
      Caption         =   "Tiempo de Nestbolt para acomodar (s)"
      Height          =   255
      Left            =   240
      Top             =   3040
      Width           =   3600
      Visible         =   0   'False
   End
   Begin VB.TextBox txtSegundosM 
      Text            =   ""
      Height          =   315
      Left            =   3920
      Top             =   3010
      Width           =   1500
      Visible         =   0   'False
   End
   Begin VB.Label lblRotacionesM 
      Caption         =   "Giro de piezas"
      Height          =   255
      Left            =   240
      Top             =   2540
      Width           =   3600
      Visible         =   0   'False
   End
   Begin VB.ComboBox cboRotacionesM 
      Text            =   ""
      Height          =   315
      Left            =   3920
      Top             =   2510
      Width           =   3000
      Visible         =   0   'False
   End
   Begin VB.Label lblGeneralM 
      Caption         =   "Vacío = usar el valor general."
      Height          =   500
      Left            =   240
      Top             =   3510
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.Label lblColorNotaM 
      Caption         =   "El color del material se asigna en Asignar colores (Material del negocio): es el mismo para todos."
      Height          =   500
      Left            =   240
      Top             =   4010
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdGuardarM 
      Caption         =   "Guardar en el POS"
      Height          =   480
      Left            =   240
      Top             =   4660
      Width           =   6700
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdRegresar4 
      Caption         =   "Regresar"
      Height          =   420
      Left            =   240
      Top             =   6160
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.CommandButton cmdSalir4 
      Caption         =   "Salir"
      Height          =   420
      Left            =   3650
      Top             =   6160
      Width           =   3290
      Visible         =   0   'False
   End
   Begin VB.TextBox txtEstado 
      Text            =   ""
      MultiLine       =   -1  'True
      Locked          =   -1  'True
      Height          =   1500
      Left            =   120
      Top             =   7010
      Width           =   6960
   End
End
Attribute VB_Name = "frmPOS"
Option Explicit

' Pantallas: inicio, colores, tentativo, corte (frames que se muestran uno a la vez).
Private mHex As Variant
Private mPaleta As Variant
Private mOcupado As Boolean
' Tickets: etiqueta mostrada, folio, cuántos tentativos tiene.
Private mTkEtiqueta As Collection
Private mTkFolio As Collection
Private mTkTent As Object
' Materiales por ticket: líneas "folio|id|nombre|color".
Private mMats As Collection
' Placa entera libre por material: id → "placa|ancho|alto".
Private mNuevas As Object
' Material elegido en Corte.
Private mMatIds As Collection
Private mMatColores As Collection
Private mMatEtq As Collection
' Opciones de espacio que mandó el POS y piezas originales a reemplazar.
Private mOpciones As Collection
Private mOriginales As Collection
' Lo que se iba a mandar cuando faltaron colores: tentativo, elegir o acomodo.
Private mPendiente As String
' Respuesta del POS que todavía no llega («elegir» o «acomodo») y sus archivos.
Private mEspera As String
Private mEsperaA As String
Private mEsperaB As String
Private mEsperaT0 As Double
' Pedidos mandados (separados por |) y el aviso «trabajando» del POS, para saber qué pasó si tarda.
Private mEsperaP As String
Private mEsperaW As String
' Cuándo terminó el último botón largo: los clics que TraceDraw guardó mientras tanto se ignoran.
Private mFinOcupado As Double
' La última revisión convirtió textos a curvas (hay que volver a tomar las figuras).
Private mConvirtio As Boolean
Const ESPERA_CORTA As Double = 15
' Lo más que el panel espera solo al POS; si no lo ha tomado en SIN_POS segundos, deja de esperar.
Const ESPERA_MAX As Double = 240
Const SIN_POS As Double = 30
Private mSinRevisar As Boolean
Private mFaltantes As Collection
' Configuración de materiales: líneas C del POS y valores generales.
Private mCfg As Collection
Private mCfgEtq As Collection
Private mGeneral As Variant

' ---------------------------------------------------------------- general

Private Sub UserForm_Initialize()
    Dim n As Variant, i As Long, paso As String
    On Error GoTo Fallo
    paso = "carpeta"
    txtBandeja.Text = Bandeja()
    txtMaxPlacas.Text = GetSetting(APP, "General", "MaxPedacerias", "10")
    paso = "operaciones"
    n = NombresOperacion()
    For i = 0 To UBound(n)
        cboOperacion.AddItem n(i)
    Next i
    cboOperacion.ListIndex = 0
    For i = 0 To UBound(n)
        cboOpFaltante.AddItem n(i)
    Next i
    cboOpFaltante.ListIndex = 0
    paso = "paleta"
    LlenarPaleta
    paso = "colores"
    LlenarColores
    Set mOpciones = New Collection
    Set mOriginales = New Collection
    Mostrar "inicio"
    Exit Sub
Fallo:
    MsgBox "El panel abrió con un problema en: " & paso & vbCrLf & "Detalle: " & Err.Number & " " & Err.Description, vbExclamation, "POS Láser"
End Sub

Private Sub Estado(ByVal t As String)
    txtEstado.Text = t
End Sub

Private Sub Mostrar(ByVal cual As String)
    PonerPantalla cual
    If cual = "inicio" Then Estado "Elige qué vas a hacer."
    If cual = "colores" Then Estado "Selecciona una figura con el color (o elígelo en «Color»), elige la operación y presiona Asignar."
    If cual = "tentativo" Then Estado "Elige el folio y presiona Guardar tentativo."
    If cual = "materiales" Then Estado "Elige el material (busca por nombre, proveedor o lugar), cambia los valores y Guardar en el POS."
    If cual = "corte" Then Estado "Primero el folio, luego el material. Después: Nuevo (placa completa) o selecciona tus piezas y Elegir espacio."
End Sub

Private Sub GuardarBandeja()
    Dim b As String
    b = Trim(txtBandeja.Text)
    Do While Right(b, 1) = "/" Or Right(b, 1) = "\"
        b = Left(b, Len(b) - 1)
    Loop
    If b <> "" Then SaveSetting APP, "General", "Bandeja", b
End Sub

Private Sub cmdBandeja_Click()
    Dim c As String
    On Error Resume Next
    c = ScriptTools.GetFolder(txtBandeja.Text, "Carpeta bandeja del POS")
    If c <> "" Then txtBandeja.Text = c
    GuardarBandeja
End Sub

Private Sub cmdIrColores_Click()
    Mostrar "colores"
End Sub

Private Sub cmdIrTentativo_Click()
    GuardarBandeja
    If CargarDatos() Then LlenarFolios cboFolioT, ""
    Mostrar "tentativo"
    PonerFolioGuardado cboFolioT, True
End Sub

Private Sub cmdIrCorte_Click()
    GuardarBandeja
    If CargarDatos() Then LlenarFolios cboFolioC, ""
    Mostrar "corte"
    PonerFolioGuardado cboFolioC, False
End Sub

Private Sub cmdRegresar1_Click()
    Mostrar "inicio"
End Sub
Private Sub cmdRegresar2_Click()
    Mostrar "inicio"
End Sub
Private Sub cmdRegresar3_Click()
    Mostrar "inicio"
End Sub
Private Sub cmdSalir0_Click()
    Unload Me
End Sub
Private Sub cmdSalir1_Click()
    Unload Me
End Sub
Private Sub cmdSalir2_Click()
    Unload Me
End Sub
Private Sub cmdSalir3_Click()
    Unload Me
End Sub

' ---------------------------------------------------------------- datos del POS

Private Function CargarDatos() As Boolean
    Dim lineas As Collection, i As Long, p As Variant, l As String
    CargarDatos = False
    Set mTkEtiqueta = New Collection
    Set mTkFolio = New Collection
    Set mTkTent = CreateObject("Scripting.Dictionary")
    Set mMats = New Collection
    Set mNuevas = CreateObject("Scripting.Dictionary")
    Set mCfg = New Collection
    On Error GoTo Fallo
    Set lineas = LeerLineas(RutaDatos())
    If lineas.Count = 0 Then
        Estado "No encuentro los datos del POS en " & RutaDatos() & vbCrLf & "Abre el POS (los escribe solo cada pocos segundos) y revisa la carpeta bandeja."
        Exit Function
    End If
    For i = 1 To lineas.Count
        l = lineas.Item(i)
        p = Split(l, "|")
        Select Case p(0)
        Case "T"
            mTkFolio.Add p(1)
            mTkEtiqueta.Add p(1) & " · " & p(2) & " · " & p(3)
            mTkTent(CStr(p(1))) = CLng(p(4))
        Case "M"
            ' folio|id|nombre|color|proveedor|lugar
            l = p(1) & "|" & p(2) & "|" & p(3) & "|" & p(4)
            If UBound(p) >= 5 Then l = l & "|" & p(5) Else l = l & "|"
            If UBound(p) >= 6 Then l = l & "|" & p(6) Else l = l & "|"
            mMats.Add l
        Case "N"
            mNuevas(CStr(p(1))) = p(2) & "|" & p(3) & "|" & p(4)
        Case "G"
            mGeneral = p
        Case "C"
            mCfg.Add l
        End Select
    Next i
    CargarDatos = True
    Exit Function
Fallo:
    Estado "No pude leer los datos del POS: " & Err.Description & vbCrLf & "(Esta versión de TraceDraw debe poder leer archivos desde las macros.)"
End Function

' Llena el desplegable de folios con los que contienen el texto (sin distinguir mayúsculas).
Private Sub LlenarFolios(ByVal cbo As Object, ByVal texto As String)
    Dim i As Long, t As String
    If mTkEtiqueta Is Nothing Then Exit Sub
    mOcupado = True
    t = LCase(Trim(texto))
    cbo.Clear
    For i = 1 To mTkEtiqueta.Count
        If t = "" Or InStr(LCase(mTkEtiqueta.Item(i)), t) > 0 Then cbo.AddItem mTkEtiqueta.Item(i)
    Next i
    cbo.Text = texto
    mOcupado = False
End Sub

Private Sub PonerFolioGuardado(ByVal cbo As Object, ByVal esTentativo As Boolean)
    Dim f As String, i As Long
    f = GetSetting(APP, "General", "Folio", "")
    If f = "" Or mTkFolio Is Nothing Then Exit Sub
    For i = 1 To mTkFolio.Count
        If mTkFolio.Item(i) = f Then
            mOcupado = True
            cbo.Text = mTkEtiqueta.Item(i)
            mOcupado = False
            FolioElegido cbo, esTentativo
        End If
    Next i
End Sub

' El folio de lo que está escrito/elegido ("" si no es uno de la lista).
Private Function FolioDe(ByVal cbo As Object) As String
    Dim i As Long, t As String
    FolioDe = ""
    If mTkEtiqueta Is Nothing Then Exit Function
    t = Trim(cbo.Text)
    For i = 1 To mTkEtiqueta.Count
        If mTkEtiqueta.Item(i) = t Or UCase(mTkFolio.Item(i)) = UCase(t) Then
            FolioDe = mTkFolio.Item(i)
            Exit Function
        End If
    Next i
End Function

Private Function TentativosDe(ByVal folio As String) As Long
    TentativosDe = 0
    If mTkTent.Exists(folio) Then TentativosDe = mTkTent(folio)
End Function

Private Sub FolioElegido(ByVal cbo As Object, ByVal esTentativo As Boolean)
    Dim folio As String, i As Long
    folio = FolioDe(cbo)
    If folio = "" Then Exit Sub
    SaveSetting APP, "General", "Folio", folio
    If esTentativo Then
        For i = 1 To mTkFolio.Count
            If mTkFolio.Item(i) = folio Then lblInfoT.Caption = mTkEtiqueta.Item(i) & IIf(TentativosDe(folio) > 0, vbCrLf & "Ya tiene " & TentativosDe(folio) & " tentativo(s).", "")
        Next i
    Else
        LlenarMateriales folio
    End If
End Sub

Private Sub cboFolioT_Change()
    If mOcupado Then Exit Sub
    If FolioDe(cboFolioT) <> "" Then
        FolioElegido cboFolioT, True
    Else
        LlenarFolios cboFolioT, cboFolioT.Text
    End If
End Sub

Private Sub cboFolioC_Change()
    If mOcupado Then Exit Sub
    If FolioDe(cboFolioC) <> "" Then
        FolioElegido cboFolioC, False
    Else
        cboMaterialC.Clear
        LlenarFolios cboFolioC, cboFolioC.Text
    End If
End Sub

Private Sub LlenarMateriales(ByVal folio As String)
    Dim i As Long, p As Variant, etq As String
    Set mMatIds = New Collection
    Set mMatColores = New Collection
    Set mMatEtq = New Collection
    For i = 1 To mMats.Count
        p = Split(mMats.Item(i), "|")
        If p(0) = folio Then
            ' nombre · proveedor · lugar: el mismo material puede venir de varios proveedores.
            etq = p(2)
            If Trim(p(4)) <> "" Then etq = etq & " · " & p(4)
            If Trim(p(5)) <> "" Then etq = etq & " · " & p(5)
            mMatEtq.Add etq
            mMatIds.Add p(1)
            mMatColores.Add p(3)
        End If
    Next i
    FiltrarMateriales ""
    If mMatIds.Count = 0 Then
        Estado "El ticket " & folio & " no tiene materiales del catálogo. Agrégalos en el POS."
    Else
        mOcupado = True
        cboMaterialC.Text = mMatEtq.Item(1)
        mOcupado = False
        Estado "Material: " & cboMaterialC.Text & IIf(mMatIds.Count > 1, " (escribe para buscar otro)", "") & ". Ahora Nuevo (placa completa) o selecciona tus piezas y Elegir espacio."
    End If
End Sub

Private Sub FiltrarMateriales(ByVal texto As String)
    Dim i As Long, t As String
    If mMatEtq Is Nothing Then Exit Sub
    mOcupado = True
    t = LCase(Trim(texto))
    cboMaterialC.Clear
    For i = 1 To mMatEtq.Count
        If t = "" Or InStr(LCase(mMatEtq.Item(i)), t) > 0 Then cboMaterialC.AddItem mMatEtq.Item(i)
    Next i
    cboMaterialC.Text = texto
    mOcupado = False
End Sub

Private Sub cboMaterialC_Change()
    If mOcupado Then Exit Sub
    If MaterialElegido() > 0 Then
        Estado "Material: " & cboMaterialC.Text & ". Ahora Nuevo (placa completa) o selecciona tus piezas y Elegir espacio."
    Else
        FiltrarMateriales cboMaterialC.Text
    End If
End Sub

' Posición (desde 1) del material escrito/elegido; -1 si no es uno del ticket.
Private Function MaterialElegido() As Long
    Dim i As Long, t As String
    MaterialElegido = -1
    If mMatEtq Is Nothing Then Exit Function
    t = Trim(cboMaterialC.Text)
    For i = 1 To mMatEtq.Count
        If mMatEtq.Item(i) = t Then
            MaterialElegido = i
            Exit Function
        End If
    Next i
End Function

' ---------------------------------------------------------------- tentativo

Private Sub cmdGuardarT_Click()
    Dim folio As String, flag As String, base As String, r As Long, a As String
    folio = FolioDe(cboFolioT)
    If folio = "" Then
        Estado "Elige un folio de la lista."
        Exit Sub
    End If
    flag = "nuevo"
    If TentativosDe(folio) > 0 Then
        r = MsgBox("El ticket " & folio & " ya tiene tentativo." & vbCrLf & vbCrLf & "Sí: reemplazarlo" & vbCrLf & "No: guardarlo como otra versión", vbYesNoCancel + vbQuestion, "POS Láser")
        If r = vbCancel Then
            Estado "Cancelado."
            Exit Sub
        End If
        If r = vbYes Then flag = "reemplazar"
    End If
    If Not RevisarAntesDeMandar(FigurasDeTrabajo(), "tentativo") Then Exit Sub
    base = Bandeja() & "/" & folio & "__tentativo__" & flag & "__" & MarcaDeTiempo()
    On Error GoTo Fallo
    ' Primero el CDR (el POS lo recoge junto con el SVG).
    ActiveDocument.Export base & ".cdr", cdrCDR
    ExportarEtiquetado base & ".svg", True
    Estado "Tentativo de " & folio & IIf(flag = "reemplazar", " (reemplaza al anterior)", "") & " mandado. El POS lo guarda en unos segundos (CDR en la carpeta del ticket y SVG medido)."
    mTkTent(folio) = TentativosDe(folio) + 1
    Exit Sub
Fallo:
    Estado "No se pudo guardar: " & Err.Description
End Sub

' ---------------------------------------------------------------- corte

Private Sub cmdNuevo_Click()
    Dim folio As String, k As Long, matId As String, p As Variant
    folio = FolioDe(cboFolioC)
    k = MaterialElegido()
    If folio = "" Or k < 0 Then
        Estado "Primero el folio y luego el material (elígelo de la lista)."
        Exit Sub
    End If
    If Not HayColorMaterial() Then Exit Sub
    matId = mMatIds.Item(k)
    If Not mNuevas.Exists(matId) Then
        Estado "No hay una placa entera libre de " & cboMaterialC.Text & " en el POS. Registra la compra o usa Elegir espacio (pedacería)."
        Exit Sub
    End If
    p = Split(mNuevas(matId), "|")
    On Error GoTo Fallo
    DibujarPlaca p(0), folio, matId, CDbl(Val(p(1))), CDbl(Val(p(2)))
    Estado "Placa completa de " & cboMaterialC.Text & " (" & Round(Val(p(1)) / 10, 1) & " × " & Round(Val(p(2)) / 10, 1) & " cm) en el dibujo." & vbCrLf & "Pon tus piezas encima y presiona Mandar acomodo al POS."
    Exit Sub
Fallo:
    Estado "No se pudo dibujar la placa: " & Err.Description
End Sub

Private Sub cmdElegirEspacio_Click()
    If ClicEnCola() Then Exit Sub
    HacerElegirEspacio False
    mFinOcupado = Timer
End Sub

' «Varias pedacerías»: reparte lo seleccionado en pedacerías, de las más chicas a las más grandes,
' usando como mucho las que diga «Máx. pedacerías».
Private Sub cmdVarias_Click()
    If ClicEnCola() Then Exit Sub
    HacerElegirEspacio True
    mFinOcupado = Timer
End Sub

Private Function MaxPedacerias() As Long
    Dim n As Long
    n = CLng(Val(txtMaxPlacas.Text))
    If n < 1 Then n = 1
    If n > 20 Then n = 20
    txtMaxPlacas.Text = CStr(n)
    SaveSetting APP, "General", "MaxPedacerias", CStr(n)
    MaxPedacerias = n
End Function

Private Sub HacerElegirEspacio(ByVal varias As Boolean)
    Dim folio As String, k As Long, matId As String, carpeta As String, opc As String, errf As String, info As String
    Dim i As Long, accion As String, n As Long
    folio = FolioDe(cboFolioC)
    k = MaterialElegido()
    If folio = "" Or k < 0 Then
        Estado "Primero el folio y luego el material (elígelo de la lista)."
        Exit Sub
    End If
    If Not HayColorMaterial() Then Exit Sub
    If Not HaySeleccion() Then
        Estado "Selecciona las piezas que vas a cortar de " & cboMaterialC.Text & "."
        Exit Sub
    End If
    If Not RevisarAntesDeMandar(ActiveSelectionRange, IIf(varias, "varias", "elegir")) Then Exit Sub
    matId = mMatIds.Item(k)
    Set mOriginales = New Collection
    For i = 1 To ActiveSelectionRange.Count
        mOriginales.Add ActiveSelectionRange.Item(i)
    Next i
    carpeta = CarpetaPlantillas()
    opc = carpeta & "/" & folio & "__opciones.txt"
    errf = carpeta & "/" & folio & "__ERROR.txt"
    info = carpeta & "/" & folio & "__varias-info.txt"
    BorrarSiExiste opc
    BorrarSiExiste errf
    BorrarSiExiste info
    lstOpciones.Clear
    Set mOpciones = New Collection
    accion = "elegir"
    If varias Then
        n = MaxPedacerias()
        accion = "varias"
    End If
    Dim pedido As String, trab As String, r As String
    trab = carpeta & "/" & folio & "__trabajando.txt"
    BorrarSiExiste trab
    If varias Then
        pedido = Bandeja() & "/" & folio & "__varias__m" & matId & "__max" & n & "__" & MarcaDeTiempo() & ".svg"
    Else
        pedido = Bandeja() & "/" & folio & "__elegir__m" & matId & "__" & MarcaDeTiempo() & ".svg"
    End If
    On Error GoTo Fallo
    ExportarEtiquetado pedido, True
    ' El panel espera solo hasta que el POS conteste (TraceDraw queda ocupado mientras tanto).
    r = EsperarPOS(opc, errf, pedido, trab)
    If r <> "listo" Then
        PonerEspera "elegir", opc, errf, pedido, trab, r
        Exit Sub
    End If
    TerminarElegir opc, errf
    Exit Sub
Fallo:
    Estado "No se pudo: " & Err.Description
End Sub

' Pone en la lista las opciones que contestó el POS (o su error).
Private Sub TerminarElegir(ByVal opc As String, ByVal errf As String)
    Dim lineas As Collection, i As Long, p As Variant, tipo As String, a As String
    If HayArchivo(errf) Then
        Set lineas = LeerLineas(errf)
        a = ""
        For i = 1 To lineas.Count
            a = a & lineas.Item(i) & vbCrLf
        Next i
        Estado a
        Exit Sub
    End If
    If Not HayArchivo(opc) Then
        Estado "El POS no contestó. ¿Está abierto? Revisa que la carpeta bandeja sea la del POS."
        Exit Sub
    End If
    Set lineas = LeerLineas(opc)
    For i = 1 To lineas.Count
        p = Split(lineas.Item(i), "|")
        tipo = "Placa nueva"
        If p(1) = "pedaceria" Then tipo = "Pedacería"
        If p(1) = "placa-usada" Then tipo = "Placa usada"
        If p(1) = "varias-pedacerias" Then tipo = "Varias pedacerías"
        lstOpciones.AddItem i & ". " & tipo & " " & p(2) & " · útil " & p(3) & " cm² · sobran " & p(4) & " cm²" & IIf(i = 1, "  (recomendada)", "")
        mOpciones.Add p(0)
    Next i
    If mOpciones.Count > 0 Then lstOpciones.ListIndex = 0
    a = ""
    Dim infoF As String
    infoF = Replace(opc, "__opciones.txt", "__varias-info.txt")
    If HayArchivo(infoF) Then
        Set lineas = LeerLineas(infoF)
        For i = 1 To lineas.Count
            a = a & lineas.Item(i) & vbCrLf
        Next i
        a = a & "Si quieres usar menos pedacerías, baja «Máx. pedacerías» y vuelve a presionar Varias pedacerías." & vbCrLf
    End If
    Estado "✓ Listo, el POS terminó." & vbCrLf & a & "Elige un espacio de la lista y presiona Usar este espacio."
End Sub

Private Sub cmdUsarOpcion_Click()
    Dim ruta As String, i As Long
    If lstOpciones.ListIndex < 0 Or mOpciones.Count = 0 Then
        Estado "Primero Elegir espacio y marca una opción de la lista."
        Exit Sub
    End If
    If Not HayColorMaterial() Then Exit Sub
    ruta = CarpetaPlantillas() & "/" & mOpciones.Item(lstOpciones.ListIndex + 1)
    On Error GoTo Fallo
    ActiveLayer.Import ruta
    AcomodarPlantillaTraida
    ' Las piezas originales se reemplazan por las ya acomodadas en el espacio.
    On Error Resume Next
    For i = 1 To mOriginales.Count
        mOriginales.Item(i).Delete
    Next i
    Set mOriginales = New Collection
    If TodasLasPlacas(ActivePage.Shapes).Count > 1 Then
        Estado "Espacio puesto con tus piezas repartidas en varias pedacerías (Ctrl+Z lo deshace)." & vbCrLf & _
               "Selecciona todas las piezas y presiona Mandar acomodo: se manda un corte por cada pedacería."
    Else
        Estado "Espacio puesto en el dibujo con tus piezas acomodadas (Ctrl+Z lo deshace)." & vbCrLf & "Ajusta si quieres y presiona Mandar acomodo al POS."
    End If
    Exit Sub
Fallo:
    Estado "No pude traer la plantilla: " & Err.Description
End Sub

Private Sub cmdAcomodo_Click()
    If ClicEnCola() Then Exit Sub
    HacerAcomodo
    mFinOcupado = Timer
End Sub

Private Sub HacerAcomodo()
    Dim placas As Collection, pl As Object, p As Variant, marcados As Collection, ruta As String, res As String, i As Long, k As Long
    Dim piezas As Long, fuera As Long, aviso As String, usar As New Collection, resumen As String, todas As New Collection, total As Long
    Dim resultados As String, base As String, sinFuera As Long, pedidos As String, r As String
    If Not HayColorMaterial() Then Exit Sub
    Set placas = TodasLasPlacas(ActivePage.Shapes)
    If placas.Count = 0 Then
        Estado "No hay placa en esta página. Usa Nuevo o Elegir espacio."
        Exit Sub
    End If
    If Not HaySeleccion() Then
        Estado "Selecciona las piezas acomodadas sobre la placa que se van a cortar y vuelve a presionar Mandar acomodo."
        MsgBox "Primero selecciona las piezas que se van a cortar (las que están sobre la placa).", vbExclamation, "POS Láser"
        Exit Sub
    End If
    ' Las placas (o pedacerías) que tienen piezas seleccionadas encima.
    For k = 1 To placas.Count
        Set pl = placas.Item(k)
        p = DatosDePlaca(pl)
        If Not IsEmpty(p) Then
            Set marcados = SeleccionSobrePlaca(pl, piezas, fuera)
            If piezas > 0 Then
                usar.Add pl
                For i = 1 To marcados.Count
                    If Not EsDeLaPlantilla(marcados.Item(i)) Then todas.Add marcados.Item(i)
                Next i
            End If
        End If
    Next k
    If usar.Count = 0 Then
        Estado "Lo seleccionado no está sobre ninguna placa. Selecciona las piezas acomodadas encima de la placa."
        MsgBox "Lo que seleccionaste no está sobre la placa." & vbCrLf & "Selecciona las piezas acomodadas encima de la placa.", vbExclamation, "POS Láser"
        Exit Sub
    End If
    If Not RevisarAntesDeMandar(todas, "acomodo") Then Exit Sub
    ' Si se convirtieron textos, las figuras cambiaron: se vuelven a contar al mandar.
    For k = 1 To usar.Count
        Set pl = usar.Item(k)
        p = DatosDePlaca(pl)
        Set marcados = SeleccionSobrePlaca(pl, piezas, fuera)
        total = total + piezas
        resumen = resumen & "  · Placa " & p(0) & ": " & piezas & " pieza(s)" & vbCrLf
    Next k
    ' Lo seleccionado que no cae en ninguna placa no se manda.
    For i = 1 To ActiveSelectionRange.Count
        If Not EsDeLaPlantilla(ActiveSelectionRange.Item(i)) Then sinFuera = sinFuera + 1
    Next i
    sinFuera = sinFuera - total
    If sinFuera > 0 Then aviso = vbCrLf & "(" & sinFuera & " figura(s) seleccionada(s) están fuera de las placas y no se mandan.)"
    If MsgBox("De acuerdo a la colocación, ¿aceptas que así se realizarán los cortes?" & vbCrLf & vbCrLf & _
              "¿Estás seguro de que quieres guardar esto como el corte?" & vbCrLf & vbCrLf & _
              "Piezas seleccionadas: " & total & IIf(usar.Count > 1, " en " & usar.Count & " placas/pedacerías:", ":") & vbCrLf & resumen & aviso, vbYesNo + vbQuestion, "POS Láser") <> vbYes Then
        Estado "No se mandó nada."
        Exit Sub
    End If
    ' Un archivo por placa; el POS contesta con un resultado por archivo.
    On Error GoTo Fallo
    For k = 1 To usar.Count
        Set pl = usar.Item(k)
        p = DatosDePlaca(pl)
        Set marcados = SeleccionSobrePlaca(pl, piezas, fuera)
        base = p(1) & "__acomodar__m" & p(2) & "__placa-" & p(0) & "__" & MarcaDeTiempo()
        res = CarpetaPlantillas() & "/" & base & "__resultado.txt"
        BorrarSiExiste res
        ruta = Bandeja() & "/" & base & ".svg"
        ExportarMarcados ruta, marcados
        resultados = resultados & IIf(resultados = "", "", "|") & res
        pedidos = pedidos & IIf(pedidos = "", "", "|") & ruta
    Next k
    r = EsperarPOS(resultados, "", pedidos, "")
    If r <> "listo" Then
        PonerEspera "acomodo", resultados, "", pedidos, "", r
        Exit Sub
    End If
    TerminarAcomodo resultados
    Exit Sub
Fallo:
    Estado "No se pudo mandar: " & Err.Description
End Sub

' Espera solo la respuesta del POS: no hay que presionar nada. Termina cuando:
'   "listo"  llegaron todos los archivos de «listos» (separados por |) o el de error;
'   "sin-pos" pasaron SIN_POS segundos y el POS no ha tomado el pedido (¿está cerrado?);
'   "tarde"  pasaron ESPERA_MAX segundos. En estos dos casos queda «Ver respuesta del POS».
Private Function EsperarPOS(ByVal listos As String, ByVal errf As String, ByVal pedidos As String, ByVal trab As String) As String
    Dim t0 As Double, d As Double, n As Long
    n = UBound(Split(listos, "|")) + 1
    t0 = Timer
    Do
        If CuantosLlegaron(listos) = n Or HayArchivo(errf) Then
            Esperar 0.3
            EsperarPOS = "listo"
            Exit Function
        End If
        d = Timer - t0
        If d < 0 Then d = d + 86400
        If d > SIN_POS And CuantosLlegaron(pedidos) > 0 And Not HayArchivo(trab) Then
            EsperarPOS = "sin-pos"
            Exit Function
        End If
        If d > ESPERA_MAX Then
            EsperarPOS = "tarde"
            Exit Function
        End If
        Esperar 0.5
    Loop
End Function

Private Function CuantosLlegaron(ByVal lista As String) As Long
    Dim partes As Variant, i As Long, n As Long
    partes = Split(lista, "|")
    For i = 0 To UBound(partes)
        If HayArchivo(CStr(partes(i))) Then n = n + 1
    Next i
    CuantosLlegaron = n
End Function

' Muestra lo que contestó el POS del acomodo (uno por placa): en qué placa o pedacería quedó y cuántas piezas.
Private Sub TerminarAcomodo(ByVal lista As String)
    Dim lineas As Collection, i As Long, a As String, partes As Variant, k As Long
    partes = Split(lista, "|")
    For k = 0 To UBound(partes)
        If HayArchivo(CStr(partes(k))) Then
            Set lineas = LeerLineas(CStr(partes(k)))
            For i = 1 To lineas.Count
                a = a & lineas.Item(i) & vbCrLf
            Next i
        Else
            a = a & "(Falta la respuesta de una placa: presiona «Ver respuesta del POS» en un momento.)" & vbCrLf
        End If
        If k < UBound(partes) Then a = a & vbCrLf
    Next k
    Estado "✓ Listo, el POS terminó." & vbCrLf & a
End Sub

' El POS no contestó a tiempo: el panel suelta TraceDraw y dice qué pasó; «Ver respuesta del POS»
' recoge la respuesta después o explica en qué va.
Private Sub PonerEspera(ByVal cual As String, ByVal a As String, ByVal b As String, ByVal pedidos As String, ByVal trab As String, ByVal motivo As String)
    mEspera = cual
    mEsperaA = a
    mEsperaB = b
    mEsperaP = pedidos
    mEsperaW = trab
    mEsperaT0 = Timer
    If motivo = "sin-pos" Then
        Estado "✗ El POS no ha tomado el pedido en " & SIN_POS & " s." & vbCrLf & _
               "Revisa que el POS esté abierto y que la carpeta bandeja sea la del POS (inicio del panel)." & vbCrLf & _
               "El pedido sigue en la bandeja: cuando el POS lo tome, presiona «Ver respuesta del POS»."
    Else
        Estado "El POS sigue trabajando después de " & Int(ESPERA_MAX / 60) & " min (Nestbolt puede tardar)." & vbCrLf & _
               "Puedes seguir con tu diseño; presiona «Ver respuesta del POS» para ver si ya terminó o qué pasó."
    End If
End Sub

Private Sub cmdVerRespuesta_Click()
    Dim lleva As Double, llegaron As Boolean, lineas As Collection, t As String
    If ClicEnCola() Then Exit Sub
    If mEspera = "" Then
        Estado "No hay nada esperando respuesta del POS."
        Exit Sub
    End If
    If mEspera = "acomodo" Then
        llegaron = (CuantosLlegaron(mEsperaA) = UBound(Split(mEsperaA, "|")) + 1)
    Else
        llegaron = (HayArchivo(mEsperaA) Or HayArchivo(mEsperaB))
    End If
    If llegaron Then
        Esperar 0.3
        If mEspera = "elegir" Then TerminarElegir mEsperaA, mEsperaB Else TerminarAcomodo mEsperaA
        mEspera = ""
        mFinOcupado = Timer
        Exit Sub
    End If
    ' Todavía no: se explica en qué va.
    lleva = Timer - mEsperaT0
    If lleva < 0 Then lleva = lleva + 86400
    If mEsperaW <> "" And HayArchivo(mEsperaW) Then
        Set lineas = LeerLineas(mEsperaW)
        If lineas.Count > 0 Then t = lineas.Item(1)
        Estado "El POS sigue trabajando: " & t & vbCrLf & "Vuelve a presionar «Ver respuesta del POS» en un momento."
    ElseIf CuantosLlegaron(mEsperaP) > 0 Then
        Estado "✗ El POS todavía no toma el pedido." & vbCrLf & _
               "¿Está abierto? ¿La carpeta bandeja del panel es la del POS? (también puede estar ocupado con otro pedido)." & vbCrLf & _
               "Bandeja: " & Bandeja()
    Else
        Estado "El POS ya tomó el pedido pero no ha dejado respuesta (lleva " & Int(lleva) & " s)." & vbCrLf & _
               "Si en un minuto sigue igual, revisa en el POS › Notificaciones qué pasó."
    End If
    mFinOcupado = Timer
End Sub

' Un clic que TraceDraw guardó mientras el panel trabajaba llega justo al terminar: se ignora,
' para que un botón presionado varias veces no vuelva a empezar la misma tarea.
Private Function ClicEnCola() As Boolean
    Dim d As Double
    d = Timer - mFinOcupado
    ClicEnCola = (mFinOcupado > 0 And d >= 0 And d < 0.6)
End Function

' ---------------------------------------------------------------- colores

Private Sub LlenarPaleta()
    Dim i As Long
    cboColor.Clear
    mPaleta = ColoresDePaleta()
    For i = 0 To UBound(mPaleta)
        cboColor.AddItem mPaleta(i)
    Next i
End Sub

Private Sub LlenarColores()
    Dim tabla As Object, k As Variant, i As Long, lista() As String
    Set tabla = TablaColores()
    lstColores.Clear
    ReDim lista(0 To tabla.Count)
    i = 0
    For Each k In tabla.Keys
        If tabla(k) <> "ninguna" Then
            lstColores.AddItem k & "   →   " & NombreOperacion(tabla(k))
            lista(i) = k
            i = i + 1
        End If
    Next k
    mHex = lista
End Sub

Private Function OperacionElegida() As String
    Dim c As Variant
    c = ClavesOperacion()
    OperacionElegida = ""
    If cboOperacion.ListIndex >= 0 Then OperacionElegida = c(cboOperacion.ListIndex)
End Function

Private Sub cmdAsignar_Click()
    Dim op As String, vistos As Object, h As Variant, t As String
    op = OperacionElegida()
    If op = "" Then
        Estado "Elige la operación."
        Exit Sub
    End If
    Set vistos = CreateObject("Scripting.Dictionary")
    If HaySeleccion() Then
        JuntarColores ActiveSelectionRange, vistos
    ElseIf Trim(cboColor.Text) <> "" Then
        vistos(NormalizarHex(cboColor.Text)) = True
    End If
    If vistos.Count = 0 Then
        Estado "Selecciona en el dibujo una figura con el color, o elige el color en la lista «Color»."
        Exit Sub
    End If
    Dim mats As Object
    Set mats = ColoresDeMateriales()
    For Each h In vistos.Keys
        If mats.Exists(h) Then
            If MsgBox(h & " es el color del material " & mats(h) & "." & vbCrLf & "Si lo usas en diseños se puede confundir con la placa. ¿Asignarlo de todos modos?", vbYesNo + vbExclamation, "POS Láser") = vbYes Then
                GuardarColor h, op
                t = t & h & " "
            End If
        Else
            GuardarColor h, op
            t = t & h & " "
        End If
    Next h
    LlenarColores
    Estado t & "→ " & NombreOperacion(op)
End Sub

Private Sub cmdQuitar_Click()
    Dim h As String
    If lstColores.ListIndex < 0 Then
        Estado "Marca en la lista el color que quieres quitar."
        Exit Sub
    End If
    h = mHex(lstColores.ListIndex)
    GuardarColor h, "ninguna"
    LlenarColores
    Estado h & " ya no tiene operación."
End Sub

Private Sub cmdFabrica_Click()
    If MsgBox("¿Dejar la tabla de colores vacía, para asignar uno por uno?", vbYesNo + vbQuestion, "POS Láser") <> vbYes Then Exit Sub
    ColoresDeFabricaOtraVez
    LlenarColores
    Estado "Tabla vacía. Asigna tus colores uno por uno."
End Sub

Private Sub lstColores_Click()
    Dim tabla As Object, c As Variant, i As Long, op As String
    If lstColores.ListIndex < 0 Then Exit Sub
    cboColor.Text = mHex(lstColores.ListIndex)
    Set tabla = TablaColores()
    op = tabla(mHex(lstColores.ListIndex))
    c = ClavesOperacion()
    For i = 0 To UBound(c)
        If c(i) = op Then cboOperacion.ListIndex = i
    Next i
End Sub

Private Sub cmdRevisar_Click()
    Estado IIf(HaySeleccion(), "Selección:", "Página completa:") & vbCrLf & Resumen(FigurasDeTrabajo())
End Sub

' ---------------------------------------------------------------- antes de mandar

' Colores de los materiales del POS (para avisar si un diseño los usa).
Private Function ColoresDeMateriales() As Object
    Dim d As Object, c As String
    Set d = CreateObject("Scripting.Dictionary")
    c = ColorMaterialTD()
    If c <> "" Then d(c) = "material del negocio"
    Set ColoresDeMateriales = d
End Function

' Sin color de material no se puede dibujar ni mandar placas.
Private Function HayColorMaterial() As Boolean
    HayColorMaterial = (ColorMaterialTD() <> "")
    If Not HayColorMaterial Then
        Estado "Primero asigna el color del material: inicio › Asignar colores › Operación «Material del negocio (placa y pedacería)»."
        MsgBox "Falta el color del material." & vbCrLf & vbCrLf & "Ve a Asignar colores, elige el color con el que quieres ver las placas y la pedacería y asígnale la operación «Material del negocio»." & vbCrLf & "Así no se confunde el material con tu diseño.", vbExclamation, "POS Láser"
    End If
End Function

' Revisa colores antes de mandar. True = se puede mandar ya.
' Si faltan colores pregunta: Sí = mandar así (lo sin operación no se manda), No = establecerlos, Cancelar.
Private Function RevisarAntesDeMandar(ByVal figuras As Object, ByVal accion As String) As Boolean
    Dim sinOp As Object, cuenta As Object, textos As Long, mats As Object, vistos As Object, h As Variant
    Dim aviso As String, choque As String, r As Long
    RevisarAntesDeMandar = True
    If mSinRevisar Then
        mSinRevisar = False
        Exit Function
    End If
    Set sinOp = CreateObject("Scripting.Dictionary")
    Set cuenta = CreateObject("Scripting.Dictionary")
    mConvirtio = False
    AnalizarColores figuras, sinOp, cuenta, textos
    ' Los textos el POS no los puede medir ni cortar: se ofrecen convertir a curvas.
    If textos > 0 Then
        r = MsgBox(textos & " texto(s) sin convertir a curvas: el POS no los puede medir ni cortar como texto." & vbCrLf & vbCrLf & _
                   "Sí: convertirlos a curvas ahora y seguir (Ctrl+Z lo deshace)" & vbCrLf & _
                   "No: mandar sin esos textos" & vbCrLf & _
                   "Cancelar: no mandar", vbYesNoCancel + vbQuestion, "POS Láser")
        If r = vbCancel Then
            RevisarAntesDeMandar = False
            Estado "No se mandó nada."
            Exit Function
        End If
        If r = vbYes Then
            Dim fallas As Long, hechos As Long
            fallas = 0
            hechos = ConvertirTextos(figuras, fallas)
            If fallas > 0 Then
                MsgBox "TraceDraw no pudo convertir " & fallas & " texto(s)." & vbCrLf & _
                       "Selecciónalos, conviértelos a curvas a mano (menú Objeto) y vuelve a mandar.", vbExclamation, "POS Láser"
                RevisarAntesDeMandar = False
                Estado "Falta convertir " & fallas & " texto(s) a curvas."
                Exit Function
            End If
            mConvirtio = (hechos > 0)
            Set sinOp = CreateObject("Scripting.Dictionary")
            Set cuenta = CreateObject("Scripting.Dictionary")
            textos = 0
            AnalizarColores figuras, sinOp, cuenta, textos
        End If
        textos = 0
    End If
    Set mats = ColoresDeMateriales()
    Set vistos = CreateObject("Scripting.Dictionary")
    JuntarColores figuras, vistos
    For Each h In vistos.Keys
        If mats.Exists(h) Then choque = choque & h & " (" & mats(h) & ") "
    Next h
    If sinOp.Count > 0 Then aviso = aviso & "Estos colores no tienen operación y NO se mandarán: " & Join(sinOp.Keys, ", ") & vbCrLf
    If accion <> "tentativo" And Not cuenta.Exists("corte") Then aviso = aviso & "Nada está marcado como Corte: el POS no encontrará piezas." & vbCrLf
    If choque <> "" Then aviso = aviso & "Ojo: " & choque & "es el color de un material; úsalo solo para placas y pedacería." & vbCrLf
    If textos > 0 Then aviso = aviso & textos & " texto(s) sin convertir a curvas." & vbCrLf
    If aviso = "" Then Exit Function
    If sinOp.Count = 0 Then
        RevisarAntesDeMandar = (MsgBox(aviso & vbCrLf & "¿Mandar de todos modos?", vbYesNo + vbExclamation, "POS Láser") = vbYes)
        Exit Function
    End If
    r = MsgBox(aviso & vbCrLf & "Sí: mandar así" & vbCrLf & "No: establecer esos colores ahora" & vbCrLf & "Cancelar: no mandar", vbYesNoCancel + vbExclamation, "POS Láser")
    If r = vbYes Then Exit Function
    RevisarAntesDeMandar = False
    If r = vbNo Then
        mPendiente = accion
        Set mFaltantes = New Collection
        lstFaltantes.Clear
        For Each h In sinOp.Keys
            mFaltantes.Add CStr(h)
            lstFaltantes.AddItem h & "   →   sin asignar"
        Next h
        lstFaltantes.ListIndex = 0
        Mostrar "faltantes"
        Estado "Marca un color, elige su operación y presiona Asignar. Luego Listo, mandar."
    Else
        Estado "Cancelado."
    End If
End Function

Private Sub cmdAsignarFaltante_Click()
    Dim h As String, c As Variant, op As String, mats As Object
    If lstFaltantes.ListIndex < 0 Then
        Estado "Marca un color de la tabla."
        Exit Sub
    End If
    c = ClavesOperacion()
    If cboOpFaltante.ListIndex < 0 Then Exit Sub
    op = c(cboOpFaltante.ListIndex)
    h = mFaltantes.Item(lstFaltantes.ListIndex + 1)
    Set mats = ColoresDeMateriales()
    If mats.Exists(h) Then
        If MsgBox(h & " es el color del material " & mats(h) & "." & vbCrLf & "Si lo usas en diseños se puede confundir con la placa. ¿Asignarlo de todos modos?", vbYesNo + vbExclamation, "POS Láser") <> vbYes Then Exit Sub
    End If
    GuardarColor h, op
    lstFaltantes.List(lstFaltantes.ListIndex) = h & "   →   " & NombreOperacion(op)
    LlenarColores
    Estado h & " → " & NombreOperacion(op)
End Sub

Private Sub cmdMandarFaltantes_Click()
    Dim accion As String
    accion = mPendiente
    mPendiente = ""
    ' Lo que siga sin operación no se manda; no se vuelve a preguntar.
    mSinRevisar = True
    If accion = "tentativo" Then
        Mostrar "tentativo"
        cmdGuardarT_Click
    ElseIf accion = "elegir" Then
        Mostrar "corte"
        cmdElegirEspacio_Click
    ElseIf accion = "varias" Then
        Mostrar "corte"
        cmdVarias_Click
    ElseIf accion = "acomodo" Then
        Mostrar "corte"
        cmdAcomodo_Click
    End If
    mSinRevisar = False
End Sub

Private Sub cmdCancelarFaltantes_Click()
    If mPendiente = "tentativo" Then Mostrar "tentativo" Else Mostrar "corte"
    mPendiente = ""
    Estado "Cancelado."
End Sub

' ---------------------------------------------------------------- configuración de materiales

Private Sub cmdRegresar4_Click()
    Mostrar "inicio"
End Sub
Private Sub cmdSalir4_Click()
    Unload Me
End Sub

Private Sub cmdIrMateriales_Click()
    Dim i As Long, p As Variant, etq As String, opciones As Variant
    GuardarBandeja
    Mostrar "materiales"
    cboRotacionesM.Clear
    opciones = Array("General", "Libre", "Cada 90°", "Cada 180°", "Solo 0° y 180° (veta)", "Sin girar")
    For i = 0 To UBound(opciones)
        cboRotacionesM.AddItem opciones(i)
    Next i
    If Not CargarDatos() Then Exit Sub
    Set mCfgEtq = New Collection
    For i = 1 To mCfg.Count
        p = Split(mCfg.Item(i), "|")
        etq = p(2)
        If Trim(p(3)) <> "" Then etq = etq & " · " & p(3)
        If Trim(p(4)) <> "" Then etq = etq & " · " & p(4)
        mCfgEtq.Add etq
    Next i
    If IsArray(mGeneral) Then lblGeneralM.Caption = "Vacío = usar el valor general: margen " & mGeneral(1) & " mm · separación " & mGeneral(2) & " mm · giro " & TextoGiro(CStr(mGeneral(3))) & " · " & mGeneral(4) & " s."
    FiltrarMaterialesM ""
End Sub

Private Function TextoGiro(ByVal r As String) As String
    TextoGiro = r
    If r = "" Then TextoGiro = "General"
    If LCase(r) = "libre" Then TextoGiro = "Libre"
    If r = "90" Then TextoGiro = "Cada 90°"
    If r = "180" Then TextoGiro = "Cada 180°"
    If r = "0,180" Then TextoGiro = "Solo 0° y 180° (veta)"
    If r = "0" Then TextoGiro = "Sin girar"
End Function

Private Function ValorGiro(ByVal texto As String) As String
    ValorGiro = ""
    If texto = "Libre" Then ValorGiro = "libre"
    If texto = "Cada 90°" Then ValorGiro = "90"
    If texto = "Cada 180°" Then ValorGiro = "180"
    If texto = "Solo 0° y 180° (veta)" Then ValorGiro = "0,180"
    If texto = "Sin girar" Then ValorGiro = "0"
End Function

Private Sub FiltrarMaterialesM(ByVal texto As String)
    Dim i As Long, t As String
    If mCfgEtq Is Nothing Then Exit Sub
    mOcupado = True
    t = LCase(Trim(texto))
    cboMaterialM.Clear
    For i = 1 To mCfgEtq.Count
        If t = "" Or InStr(LCase(mCfgEtq.Item(i)), t) > 0 Then cboMaterialM.AddItem mCfgEtq.Item(i)
    Next i
    cboMaterialM.Text = texto
    mOcupado = False
End Sub

Private Function MaterialM() As Long
    Dim i As Long
    MaterialM = -1
    If mCfgEtq Is Nothing Then Exit Function
    For i = 1 To mCfgEtq.Count
        If mCfgEtq.Item(i) = Trim(cboMaterialM.Text) Then
            MaterialM = i
            Exit Function
        End If
    Next i
End Function

Private Sub cboMaterialM_Change()
    Dim k As Long, p As Variant
    If mOcupado Then Exit Sub
    k = MaterialM()
    If k < 0 Then
        FiltrarMaterialesM cboMaterialM.Text
        Exit Sub
    End If
    p = Split(mCfg.Item(k), "|")
    txtMargenM.Text = p(5)
    txtSeparacionM.Text = p(6)
    cboRotacionesM.Text = TextoGiro(CStr(p(7)))
    txtSegundosM.Text = p(8)
    Estado "Material: " & cboMaterialM.Text & ". Cambia los valores y Guardar en el POS."
End Sub

Private Sub cmdGuardarM_Click()
    Dim k As Long, p As Variant, ruta As String, res As String, f As Integer, t0 As Double, lineas As Collection
    k = MaterialM()
    If k < 0 Then
        Estado "Elige un material de la lista."
        Exit Sub
    End If
    p = Split(mCfg.Item(k), "|")
    res = Bandeja() & "/_pos/config-material-resultado.txt"
    BorrarSiExiste res
    ruta = Bandeja() & "/panel__config-material__m" & p(1) & "__" & MarcaDeTiempo() & ".txt"
    On Error GoTo Fallo
    f = FreeFile
    Open ruta For Output As #f
    Print #f, "margen_borde_mm=" & Trim(txtMargenM.Text)
    Print #f, "separacion_mm=" & Trim(txtSeparacionM.Text)
    Print #f, "rotaciones=" & ValorGiro(cboRotacionesM.Text)
    Print #f, "segundos_acomodo=" & Trim(txtSegundosM.Text)
    Close #f
    Estado "Guardando en el POS…"
    If Not EsperarArchivos(res, "", ESPERA_CORTA) Then
        Estado "El POS no contestó todavía. ¿Está abierto? Si sí, la configuración se guarda en cuanto la lea."
        mFinOcupado = Timer
        Exit Sub
    End If
    mFinOcupado = Timer
    Set lineas = LeerLineas(res)
    If lineas.Count > 0 Then Estado lineas.Item(1)
    CargarDatos
    Exit Sub
Fallo:
    Estado "No se pudo guardar: " & Err.Description
End Sub

' Generado por generar-frm.py: muestra los controles de una pantalla y oculta los de las demás.
Private Sub PonerPantalla(ByVal cual As String)
    lblInicio.Visible = (cual = "inicio")
    cmdIrColores.Visible = (cual = "inicio")
    cmdIrTentativo.Visible = (cual = "inicio")
    cmdIrCorte.Visible = (cual = "inicio")
    cmdIrMateriales.Visible = (cual = "inicio")
    lblBandeja.Visible = (cual = "inicio")
    txtBandeja.Visible = (cual = "inicio")
    cmdBandeja.Visible = (cual = "inicio")
    cmdSalir0.Visible = (cual = "inicio")
    lstColores.Visible = (cual = "colores")
    lblColor.Visible = (cual = "colores")
    cboColor.Visible = (cual = "colores")
    lblOperacion.Visible = (cual = "colores")
    cboOperacion.Visible = (cual = "colores")
    cmdAsignar.Visible = (cual = "colores")
    cmdQuitar.Visible = (cual = "colores")
    cmdFabrica.Visible = (cual = "colores")
    cmdRevisar.Visible = (cual = "colores")
    cmdRegresar1.Visible = (cual = "colores")
    cmdSalir1.Visible = (cual = "colores")
    lblFolioT.Visible = (cual = "tentativo")
    cboFolioT.Visible = (cual = "tentativo")
    lblInfoT.Visible = (cual = "tentativo")
    cmdGuardarT.Visible = (cual = "tentativo")
    lblNotaT.Visible = (cual = "tentativo")
    cmdRegresar2.Visible = (cual = "tentativo")
    cmdSalir2.Visible = (cual = "tentativo")
    lblFolioC.Visible = (cual = "corte")
    cboFolioC.Visible = (cual = "corte")
    lblMaterialC.Visible = (cual = "corte")
    cboMaterialC.Visible = (cual = "corte")
    cmdNuevo.Visible = (cual = "corte")
    cmdElegirEspacio.Visible = (cual = "corte")
    cmdVarias.Visible = (cual = "corte")
    lblMaxPlacas.Visible = (cual = "corte")
    txtMaxPlacas.Visible = (cual = "corte")
    lstOpciones.Visible = (cual = "corte")
    cmdUsarOpcion.Visible = (cual = "corte")
    cmdAcomodo.Visible = (cual = "corte")
    cmdVerRespuesta.Visible = (cual = "corte")
    cmdRegresar3.Visible = (cual = "corte")
    cmdSalir3.Visible = (cual = "corte")
    lblFaltantes.Visible = (cual = "faltantes")
    lstFaltantes.Visible = (cual = "faltantes")
    lblOpFaltante.Visible = (cual = "faltantes")
    cboOpFaltante.Visible = (cual = "faltantes")
    cmdAsignarFaltante.Visible = (cual = "faltantes")
    cmdMandarFaltantes.Visible = (cual = "faltantes")
    cmdCancelarFaltantes.Visible = (cual = "faltantes")
    lblMaterialM.Visible = (cual = "materiales")
    cboMaterialM.Visible = (cual = "materiales")
    lblMargenM.Visible = (cual = "materiales")
    txtMargenM.Visible = (cual = "materiales")
    lblSeparacionM.Visible = (cual = "materiales")
    txtSeparacionM.Visible = (cual = "materiales")
    lblSegundosM.Visible = (cual = "materiales")
    txtSegundosM.Visible = (cual = "materiales")
    lblRotacionesM.Visible = (cual = "materiales")
    cboRotacionesM.Visible = (cual = "materiales")
    lblGeneralM.Visible = (cual = "materiales")
    lblColorNotaM.Visible = (cual = "materiales")
    cmdGuardarM.Visible = (cual = "materiales")
    cmdRegresar4.Visible = (cual = "materiales")
    cmdSalir4.Visible = (cual = "materiales")
    Select Case cual
    Case "inicio": lblTitulo.Caption = "POS Láser"
    Case "colores": lblTitulo.Caption = "Colores de operación (valen para todos los dibujos)"
    Case "tentativo": lblTitulo.Caption = "Tentativo"
    Case "corte": lblTitulo.Caption = "Corte"
    Case "faltantes": lblTitulo.Caption = "Establecer colores"
    Case "materiales": lblTitulo.Caption = "Configuración de materiales"
    End Select
End Sub
