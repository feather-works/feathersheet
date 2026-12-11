' Dictionary com referência (As New Scripting.Dictionary): Item, Remove, Keys() e Items() como vetores.
'@espera A1 = 2
'@espera A2 = b
'@espera A3 = 20
'@espera A4 = 30
'@espera A5 = TRUE
Sub Teste()
    Dim d As New Scripting.Dictionary, chaves As Variant, itens As Variant
    d.CompareMode = vbTextCompare
    d("a") = 10
    d("b") = 20
    d("c") = 30
    d.Remove "a"
    chaves = d.Keys
    itens = d.Items
    Range("A1").Value = d.Count
    Range("A2").Value = chaves(0)
    Range("A3").Value = itens(0)
    Range("A4").Value = d.Item("c")
    Range("A5").Value = d.Exists("B")
End Sub
