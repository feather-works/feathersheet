' On Error Resume Next: divisão por zero, aba que não existe e Err.Clear.
'@pendente divisão por zero não dá o erro 11 (o JS dá Infinity)
'@espera A1 = 11
'@espera A2 = 0
'@espera A3 = TRUE
'@espera A4 = continua
Sub Teste()
    Dim x As Double, ws As Worksheet
    On Error Resume Next
    x = 1 / 0
    Range("A1").Value = Err.Number
    Err.Clear
    Range("A2").Value = Err.Number
    Set ws = Worksheets("NaoExiste")
    Range("A3").Value = ws Is Nothing
    On Error GoTo 0
    Range("A4").Value = "continua"
End Sub
