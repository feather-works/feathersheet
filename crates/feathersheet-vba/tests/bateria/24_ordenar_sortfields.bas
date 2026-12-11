' Ordenação do gravador de macros do Excel 2007+: Sort.SortFields com duas chaves.
'@dados A1 = Setor | Nome
'@dados A2 = TI | Zeca
'@dados A3 = RH | Lia
'@dados A4 = TI | Ana
'@dados A5 = RH | Bel
'@espera A2 = RH
'@espera B2 = Bel
'@espera B3 = Lia
'@espera A4 = TI
'@espera B4 = Ana
'@espera B5 = Zeca
Sub Teste()
    Dim ws As Worksheet
    Set ws = ActiveSheet
    ws.Sort.SortFields.Clear
    ws.Sort.SortFields.Add Key:=ws.Range("A2:A5"), SortOn:=xlSortOnValues, Order:=xlAscending, DataOption:=xlSortNormal
    ws.Sort.SortFields.Add Key:=ws.Range("B2:B5"), SortOn:=xlSortOnValues, Order:=xlAscending, DataOption:=xlSortNormal
    With ws.Sort
        .SetRange ws.Range("A1:B5")
        .Header = xlYes
        .MatchCase = False
        .Orientation = xlTopToBottom
        .Apply
    End With
End Sub
