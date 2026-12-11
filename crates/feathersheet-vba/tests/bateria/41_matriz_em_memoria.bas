' Lê a faixa inteira para uma matriz, calcula em memória e devolve de uma vez (o jeito rápido).
'@dados A1 = 1 | 10
'@dados A2 = 2 | 20
'@dados A3 = 3 | 30
'@espera D1 = 11
'@espera D3 = 33
'@espera E1 = 3
Sub Teste()
    Dim dados As Variant, saida() As Double, i As Long
    dados = Range("A1:B3").Value
    ReDim saida(1 To UBound(dados, 1), 1 To 1)
    For i = 1 To UBound(dados, 1)
        saida(i, 1) = dados(i, 1) + dados(i, 2)
    Next i
    Range("D1").Resize(UBound(saida, 1), 1).Value = saida
    Range("E1").Value = UBound(dados, 1)
End Sub
