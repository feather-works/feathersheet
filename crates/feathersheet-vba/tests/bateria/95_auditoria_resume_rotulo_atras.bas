' Auditoria: Resume para um rótulo antes do erro (tentar de novo), padrão comum de "tentar 3 vezes".
'@espera A1 = 3
'@espera A2 = 5
Sub Teste()
    Dim d As Double, x As Double, n As Long
    On Error GoTo Trata
Tentar:
    x = 10 / d
    Range("A1").Value = n
    Range("A2").Value = x
    Exit Sub
Trata:
    n = n + 1
    If n >= 3 Then d = 2
    Resume Tentar
End Sub
