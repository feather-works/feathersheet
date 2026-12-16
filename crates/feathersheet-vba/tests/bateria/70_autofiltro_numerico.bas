' AutoFilter com dois critérios numéricos (xlAnd), contagem do visível pelo SUBTOTAL(103), soma visível da coluna inteira (SUBTOTAL 9) e ShowAllData.
'@dados A1 = Item | Valor
'@dados A2 = a | 10
'@dados A3 = b | 25
'@dados A4 = c | 40
'@dados A5 = d | 55
'@espera D1 = 67
'@espera D2 = TRUE
'@espera D3 = FALSE
Sub Teste()
    Range("A1:B5").AutoFilter Field:=2, Criteria1:=">=20", Operator:=xlAnd, Criteria2:="<50"
    Range("D1").Value = Application.WorksheetFunction.Subtotal(103, Range("A2:A5")) + Application.WorksheetFunction.Subtotal(9, Range("B:B"))
    Range("D2").Value = Rows(2).Hidden
    ActiveSheet.ShowAllData
    Range("D3").Value = Rows(2).Hidden
    ActiveSheet.AutoFilterMode = False
End Sub
