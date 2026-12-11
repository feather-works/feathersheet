' CurrentRegion e UsedRange para medir a tabela.
'@dados A1 = Mes | Valor
'@dados A2 = Jan | 10
'@dados A3 = Fev | 20
'@dados A4 = Mar | 30
'@espera E1 = 4
'@espera E2 = 2
'@espera E3 = $A$1:$B$4
'@espera E4 = 4
'@espera E5 = 60
Sub Teste()
    Dim rg As Range, n As Long
    Set rg = Range("A1").CurrentRegion
    Range("E1").Value = rg.Rows.Count
    Range("E2").Value = rg.Columns.Count
    Range("E3").Value = rg.Address
    n = ActiveSheet.UsedRange.Rows.Count
    Range("E4").Value = n
    Range("E5").Value = Application.Sum(rg.Columns(2))
End Sub
