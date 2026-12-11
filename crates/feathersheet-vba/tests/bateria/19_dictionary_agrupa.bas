' Soma por categoria com Scripting.Dictionary (CreateObject, a forma mais comum nos fóruns).
'@dados A1 = Categoria | Valor
'@dados A2 = Frutas | 10
'@dados A3 = Bebidas | 5
'@dados A4 = Frutas | 7
'@dados A5 = Limpeza | 3
'@dados A6 = Bebidas | 2
'@espera D1 = Frutas
'@espera E1 = 17
'@espera D2 = Bebidas
'@espera E2 = 7
'@espera D3 = Limpeza
'@espera E3 = 3
'@espera F1 = 3
'@espera F2 = TRUE
'@espera F3 = FALSE
Sub Teste()
    Dim d As Object, i As Long, k As Variant, linha As Long
    Set d = CreateObject("Scripting.Dictionary")
    For i = 2 To 6
        k = Cells(i, 1).Value
        If d.Exists(k) Then
            d(k) = d(k) + Cells(i, 2).Value
        Else
            d.Add k, Cells(i, 2).Value
        End If
    Next i
    linha = 1
    For Each k In d.Keys
        Cells(linha, 4).Value = k
        Cells(linha, 5).Value = d(k)
        linha = linha + 1
    Next k
    Range("F1").Value = d.Count
    Range("F2").Value = d.Exists("Frutas")
    Range("F3").Value = d.Exists("Carnes")
End Sub
