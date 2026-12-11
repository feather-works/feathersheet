' ClearContents, Clear e CountA.
'@dados A1 = 1 | 2
'@dados A2 = 3 | 4
'@dados A3 = 5 | 6
'@espera A1 = 
'@espera B2 = 
'@espera A3 = 5
'@espera D1 = 2
'@espera D2 = 0
Sub Teste()
    Range("A1:B2").ClearContents
    Range("D1").Value = Application.WorksheetFunction.CountA(Range("A1:B3"))
    Range("B3").Clear
    Range("A3").Font.Bold = True
    Range("D2").Value = Application.CountA(Range("B1:B3"))
End Sub
