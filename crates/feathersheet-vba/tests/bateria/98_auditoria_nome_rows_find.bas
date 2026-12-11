' Auditoria: nome definido em For Each … .Rows e em .Find (o endereço sem dígito não é coluna inteira).
'@dados A1 = 100 | 1
'@dados A2 = 100 | 2
'@dados A3 = 100 | 3
'@espera D1 = 3
'@espera D2 = $B$2
Sub Teste()
    Dim r As Range, n As Long
    ThisWorkbook.Names.Add Name:="Vendas", RefersTo:="=$B$1:$B$3"
    For Each r In Range("Vendas").Rows
        n = n + 1
    Next r
    Range("D1").Value = n
    Range("D2").Value = Range("Vendas").Find(2).Address
End Sub
