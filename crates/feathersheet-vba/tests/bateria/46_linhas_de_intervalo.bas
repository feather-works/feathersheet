' For Each nas linhas de um intervalo (rg.Rows) e rg.Rows(i)/rg.Columns(j).
'@dados A1 = 1 | 2 | 3
'@dados A2 = 4 | 5 | 6
'@espera E1 = 6
'@espera E2 = 15
'@espera F1 = 7
'@espera F2 = $A$2:$C$2
Sub Teste()
    Dim rg As Range, linha As Range, i As Long
    Set rg = Range("A1:C2")
    i = 1
    For Each linha In rg.Rows
        Cells(i, 5).Value = Application.Sum(linha)
        i = i + 1
    Next linha
    Range("F1").Value = Application.Sum(rg.Columns(2))
    Range("F2").Value = rg.Rows(2).Address
End Sub
