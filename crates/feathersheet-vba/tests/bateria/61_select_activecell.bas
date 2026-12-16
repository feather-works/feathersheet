' Macro gravada: Select, ActiveCell, Offset, Selection.
'@espera B2 = 1
'@espera B3 = 2
'@espera C2 = 5
'@espera C3 = 5
'@espera D1 = TRUE
Sub Teste()
    Range("B2").Select
    ActiveCell.Value = 1
    ActiveCell.Offset(1, 0).Value = 2
    Range("C2:C3").Select
    Selection.Value = 5
    Selection.Font.Bold = True
    Range("D1").Value = Range("C3").Font.Bold
End Sub
