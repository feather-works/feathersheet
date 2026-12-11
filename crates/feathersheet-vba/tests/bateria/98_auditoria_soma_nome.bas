' Auditoria: Application.Sum / WorksheetFunction.Sum de um nome definido (sem dígitos, não é coluna inteira).
'@dados A1 = 100 | 1
'@dados A2 = 100 | 2
'@dados A3 = 100 | 3
'@espera D1 = 6
'@espera D2 = 6
Sub Teste()
    ThisWorkbook.Names.Add Name:="Vendas", RefersTo:="=$B$1:$B$3"
    Range("D1").Value = Application.Sum(Range("Vendas"))
    Range("D2").Value = WorksheetFunction.Sum(Range("Vendas"))
End Sub
