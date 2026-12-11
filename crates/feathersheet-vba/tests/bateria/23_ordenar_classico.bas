' Range.Sort do jeito antigo (Key1/Order1/Header).
'@dados A1 = Nome | Pontos
'@dados A2 = Ana | 30
'@dados A3 = Bruno | 80
'@dados A4 = Carla | 50
'@dados A5 = Davi | 10
'@espera A1 = Nome
'@espera A2 = Bruno
'@espera B2 = 80
'@espera A3 = Carla
'@espera A5 = Davi
'@espera B5 = 10
Sub Teste()
    Range("A1:B5").Sort Key1:=Range("B1"), Order1:=xlDescending, Header:=xlYes
End Sub
