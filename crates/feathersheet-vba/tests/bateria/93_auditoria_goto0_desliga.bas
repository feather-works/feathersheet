' Auditoria: On Error GoTo 0 dentro do trecho protegido desliga o tratador; o erro sobe para quem chamou.
'@espera A1 = a
'@espera A2 = 
'@espera A3 = 
'@espera A4 = 11
Sub Interna()
    Dim d As Double, x As Double
    On Error GoTo Trata
    Range("A1").Value = "a"
    On Error GoTo 0
    x = 1 / d
    Range("A2").Value = "nunca"
    Exit Sub
Trata:
    Range("A3").Value = "tratou"
    Resume Next
End Sub
Sub Teste()
    On Error Resume Next
    Interna
    Range("A4").Value = Err.Number
End Sub
