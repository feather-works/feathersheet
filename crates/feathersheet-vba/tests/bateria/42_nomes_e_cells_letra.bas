' Nome definido pelo código, Range pelo nome e Cells com letra de coluna.
'@dados A1 = 0.25
'@dados B1 = 200
'@espera C1 = 50
'@espera C2 = 0.25
Sub Teste()
    ThisWorkbook.Names.Add Name:="Taxa", RefersTo:="=$A$1"
    Cells(1, "C").Value = Range("Taxa").Value * Cells(1, "B").Value
    Cells(2, "C").Value = Range("Taxa").Value
End Sub
