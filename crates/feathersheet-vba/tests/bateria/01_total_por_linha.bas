' Total por linha e total geral numa lista de vendas, achando a última linha com End(xlUp).
'@abas Vendas
'@dados Vendas!A1 = Produto | Qtd | Preco
'@dados Vendas!A2 = Caneta | 10 | 2
'@dados Vendas!A3 = Lapis | 5 | 1
'@dados Vendas!A4 = Caderno | 3 | 15
'@espera Vendas!D1 = Total
'@espera Vendas!D2 = 20
'@espera Vendas!D3 = 5
'@espera Vendas!D4 = 45
'@espera Vendas!D5 = 70
Option Explicit

Sub Teste()
    Dim ultima As Long, i As Long, soma As Double
    ultima = Cells(Rows.Count, 1).End(xlUp).Row
    Cells(1, 4).Value = "Total"
    For i = 2 To ultima
        Cells(i, 4).Value = Cells(i, 2).Value * Cells(i, 3).Value
        soma = soma + Cells(i, 4).Value
    Next i
    Cells(ultima + 1, 4).Value = soma
End Sub
