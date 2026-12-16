' Range.Sort com duas chaves (Key1 crescente, Key2 decrescente) e cabeçalho.
'@dados A1 = Setor | Valor
'@dados A2 = B | 1
'@dados A3 = A | 2
'@dados A4 = B | 9
'@dados A5 = A | 5
'@espera A1 = Setor
'@espera A2 = A
'@espera B2 = 5
'@espera B3 = 2
'@espera A4 = B
'@espera B4 = 9
Sub Teste()
    Range("A1:B5").Sort Key1:=Range("A2"), Order1:=xlAscending, Key2:=Range("B2"), Order2:=xlDescending, Header:=xlYes
End Sub
