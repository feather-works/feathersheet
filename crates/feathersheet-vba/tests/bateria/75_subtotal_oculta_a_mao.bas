' Subtotal como no Excel: linha oculta à mão entra no 9 e sai do 109; a filtrada sai dos dois. Também na fórmula da célula.
'@dados A1 = Item | Valor
'@dados A2 = a | 10
'@dados A3 = b | 20
'@dados A4 = c | 30
'@dados A5 = d | 40
'@espera D1 = 100
'@espera D2 = 80
'@espera D3 = 70
'@espera D4 = 50
'@espera D5 = 100
'@espera D6 = 80
Sub Teste()
    Rows(3).Hidden = True
    Range("D1").Value = WorksheetFunction.Subtotal(9, Range("B2:B5"))
    Range("D2").Value = WorksheetFunction.Subtotal(109, Range("B2:B5"))
    ' Filtra fora o 30: o 9 perde só a filtrada; o 109 perde as duas.
    Range("A1:B5").AutoFilter Field:=2, Criteria1:="<>30"
    Range("D3").Value = WorksheetFunction.Subtotal(9, Range("B2:B5"))
    Range("D4").Value = WorksheetFunction.Subtotal(109, Range("B2:B5"))
    ActiveSheet.AutoFilterMode = False
    Range("D5").Formula = "=SUBTOTAL(9,B2:B5)"
    Range("D6").Formula = "=SUBTOTAL(109,B2:B5)"
End Sub
