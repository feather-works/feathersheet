' Última linha pelo Cells.Find("*", ..., xlPrevious), CountA da coluna e CountIf.
'@dados A1 = 1
'@dados A2 = 2
'@dados A3 = 3
'@dados A4 = 4
'@espera C1 = 4
'@espera C2 = 4
'@espera C3 = 2
Sub Teste()
    Dim ultima As Long
    ultima = Cells.Find("*", SearchOrder:=xlByRows, SearchDirection:=xlPrevious).Row
    Range("C1").Value = ultima
    Range("C2").Value = Application.CountA(Range("A:A"))
    Range("C3").Value = WorksheetFunction.CountIf(Range("A1:A4"), ">2")
End Sub
