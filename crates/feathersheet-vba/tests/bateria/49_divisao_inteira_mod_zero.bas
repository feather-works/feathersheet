' Divisão inteira e Mod por zero dão o erro 11, como a barra; com divisor diferente de zero, a conta normal.
'@espera A1 = 11
'@espera A2 = 11
'@espera A3 = 2
'@espera A4 = 1
'@espera A5 = 0
Sub Teste()
    Dim z As Long, r As Long
    On Error Resume Next
    r = 7 \ z
    Range("A1").Value = Err.Number
    Err.Clear
    r = 7 Mod z
    Range("A2").Value = Err.Number
    Err.Clear
    On Error GoTo 0
    Range("A3").Value = 7 \ 3
    Range("A4").Value = 7 Mod 3
    Range("A5").Value = Err.Number
End Sub
