' Copia de uma aba para outra: Copy Destination, Copy com destino e Value = Value.
'@abas Origem, Destino
'@dados Origem!A1 = Nome | Idade
'@dados Origem!A2 = Ana | 31
'@dados Origem!A3 = Rui | 45
'@espera Destino!C1 = Nome
'@espera Destino!D3 = 45
'@espera Destino!A10 = Ana
'@espera Destino!F2 = 31
'@espera Destino!E1 = Nome
Sub Teste()
    Worksheets("Origem").Range("A1:B3").Copy Destination:=Worksheets("Destino").Range("C1")
    Worksheets("Origem").Range("A2").Copy Worksheets("Destino").Range("A10")
    Worksheets("Destino").Range("E1:F3").Value = Worksheets("Origem").Range("A1:B3").Value
End Sub
