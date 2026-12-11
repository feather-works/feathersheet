' O cabeçalho clássico de desempenho: desliga tela, eventos e cálculo e devolve no fim.
'@espera A1 = 5050
'@espera A2 = TRUE
Sub Teste()
    Dim i As Long, s As Long
    Application.ScreenUpdating = False
    Application.EnableEvents = False
    Application.DisplayAlerts = False
    Application.Calculation = xlCalculationManual
    For i = 1 To 100
        s = s + i
    Next i
    Range("A1").Value = s
    Application.Calculation = xlCalculationAutomatic
    Application.DisplayAlerts = True
    Application.EnableEvents = True
    Application.ScreenUpdating = True
    Range("A2").Value = Application.ScreenUpdating
End Sub
