' Select Case com faixas, Is e lista de textos.
'@dados A1 = 9.5
'@dados A2 = 7
'@dados A3 = 4
'@dados A4 = 10
'@dados C1 = sp
'@dados C2 = RJ
'@dados C3 = AM
'@espera B1 = A
'@espera B2 = B
'@espera B3 = D
'@espera B4 = A
'@espera D1 = Sudeste
'@espera D2 = Sudeste
'@espera D3 = Outra
Sub Teste()
    Dim i As Long, nota As Double, conceito As String
    For i = 1 To 4
        nota = Cells(i, 1).Value
        Select Case nota
            Case Is >= 9
                conceito = "A"
            Case 7 To 8.99
                conceito = "B"
            Case 5, 6
                conceito = "C"
            Case Else
                conceito = "D"
        End Select
        Cells(i, 2).Value = conceito
    Next i
    For i = 1 To 3
        Select Case UCase(Cells(i, 3).Value)
            Case "SP", "RJ", "MG", "ES": Cells(i, 4).Value = "Sudeste"
            Case Else: Cells(i, 4).Value = "Outra"
        End Select
    Next i
End Sub
