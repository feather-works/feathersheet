' Evaluate de um endereço usado como faixa: Evaluate("A1:B2").Value, [C1].Value e [D1:D2].Value = …
'@dados A1 = 1 | 2
'@dados A2 = 3 | 4
'@espera C1 = 4
'@espera C2 = 1
'@espera D1 = 7
'@espera D2 = 7
'@espera E1 = 8
Sub Teste()
    Dim v As Variant
    v = Evaluate("A1:B2").Value
    Range("C1").Value = v(2, 2)
    Range("C2").Value = [A1].Value
    [D1:D2].Value = 7
    Range("E1").Value = Evaluate("A1:B2").Cells.Count * 2
End Sub
