' Auditoria: On Error Resume Next e depois On Error GoTo Trata de novo: o segundo erro vai ao tratador.
'@espera A1 = 1
'@espera A2 = ok
Sub Teste()
    Dim d As Double, x As Double, n As Long
    On Error GoTo Trata
    On Error Resume Next
    x = 1 / d
    On Error GoTo Trata
    x = 2 / d
    Range("A1").Value = n
    Range("A2").Value = "ok"
    Exit Sub
Trata:
    n = n + 1
    Resume Next
End Sub
