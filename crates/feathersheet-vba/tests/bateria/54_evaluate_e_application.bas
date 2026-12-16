' Evaluate (com fórmula em A1, onde ele calcula, ponto decimal e na aba ativa), [colchetes], Application.Sum, Application.Match com erro devolvido (IsError) e IIf.
'@abas Base, Outra
'@dados Outra!A1 = 100
'@dados A1 = =0+1
'@dados A2 = 2
'@dados A3 = 3
'@espera B1 = 6
'@espera B2 = 12
'@espera B3 = 6
'@espera B4 = TRUE
'@espera B5 = 2
'@espera B6 = pos
'@espera B7 = 3
'@espera B8 = 3
'@espera B9 = 1.5
'@espera Base!B10 = 200
Sub Teste()
    Range("B1").Value = Evaluate("SUM(A1:A3)")
    Range("B2").Value = [SUM(A1:A3)] * 2
    Range("B3").Value = Application.Sum(Range("A1:A3"))
    Range("B4").Value = IsError(Application.Match(9, Range("A1:A3"), 0))
    Range("B5").Value = Application.Match(2, Range("A1:A3"), 0)
    Range("B6").Value = IIf(Range("A1").Value > 0, "pos", "neg")
    Range("B7").Value = Application.WorksheetFunction.Max(Range("A1:A3"))
    Range("B8").Value = Evaluate("MAX(A1,A3)")
    Range("B9").Value = Evaluate("A1*1.5")
    ' Evaluate calcula na aba ativa.
    Worksheets("Outra").Activate
    Worksheets("Base").Range("B10").Value = Evaluate("A1*2")
End Sub
