' O bloco de abertura e fechamento das macros de escritório: ScreenUpdating, Calculation, EnableEvents, DisplayAlerts, StatusBar.
'@dados A1 = 2
'@espera B1 = 4
'@espera B2 = TRUE
Sub Teste()
    Application.ScreenUpdating = False
    Application.Calculation = xlCalculationManual
    Application.EnableEvents = False
    Application.DisplayAlerts = False
    Application.StatusBar = "Processando..."
    Range("B1").Formula = "=A1*2"
    Application.Calculate
    Application.StatusBar = False
    Application.DisplayAlerts = True
    Application.EnableEvents = True
    Application.Calculation = xlCalculationAutomatic
    Application.ScreenUpdating = True
    Range("B2").Value = Application.ScreenUpdating
End Sub
