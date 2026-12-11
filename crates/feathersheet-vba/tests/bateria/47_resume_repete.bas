' On Error GoTo com Resume (sem Next): o tratador corrige o divisor e repete a instrução que falhou.
'@espera A1 = 5
'@espera A2 = 1
'@espera A3 = 11
Sub Teste()
    Dim d As Double, x As Double, n As Long, e As Long
    On Error GoTo Trata
    x = 10 / d
    Range("A1").Value = x
    Range("A2").Value = n
    Range("A3").Value = e
    Exit Sub
Trata:
    n = n + 1
    e = Err.Number
    d = 2
    Resume
End Sub
